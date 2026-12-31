"""Draws guard.gif: a simulated mower, and the answers of the real guard program.

    python3 -m pip install pillow
    cargo build --release -p aegis-guard
    python3 docs/media/make_gif.py target/release/aegis-guard

The scene is scripted. Every PROCEED and STOP in it is what the guard answered to that frame.
"""

import json
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

STEP, REACTION, BRAKE, CRUISE, REACH = 0.1, 0.2, 3.0, 1.2, 4.0  # s, s, m/s2, m/s, m
PX, W, H, BAR, LANE = 110, 880, 330, 70, 150
CHILD_X, ENTER, LEAVE, APPROVE, END = 4.5, 1.9, 4.6, 6.2, 9.0
WORDS = {"clear": "way is clear", "too_close": "too close, brake now",
         "waiting_for_person": "waiting for a person"}


def child_at(t):
    """Pixels from the lane: runs in from the top, stands, runs out at the bottom."""
    if t < ENTER:
        return -(ENTER - t) * 2.2 * PX
    return max(0.0, t - LEAVE) * 2.2 * PX


def simulate(guard):
    run = subprocess.Popen([guard, "mower"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    x, v, stopped_for, scenes = 0.9, CRUISE, None, []
    for n in range(round(END / STEP)):
        t, y = n * STEP, child_at(n * STEP)
        gap = min(REACH, CHILD_X - 0.18 - x) if abs(y) < 45 and x < CHILD_X else REACH
        frame = {"t_ms": round(t * 1000),
                 "sensors": {"forward_clearance_m": round(gap, 2), "speed_mps": round(v, 2),
                             "rain_mm": 0, "last_update_ms": 10},
                 "planned_action": {"type": "drive", "speed_mps": CRUISE}}
        if abs(t - APPROVE) < STEP / 2:
            frame["approval"] = {"token_id": "FAKE-GIF-1", "action": "drive",
                                 "issued_t_ms": frame["t_ms"], "expires_t_ms": frame["t_ms"] + 500}
        run.stdin.write(json.dumps(frame) + "\n")
        run.stdin.flush()
        answer = json.loads(run.stdout.readline())
        scenes.append((t, x, v, y, gap, answer))
        stopped_for = None if answer["decision"] == "proceed" else (stopped_for or 0) + STEP
        x += v * STEP
        if stopped_for is None:
            v = min(CRUISE, v + 1.5 * STEP)
        elif stopped_for > REACTION - 1e-9:
            v = max(0.0, v - BRAKE * STEP)
    run.stdin.close()
    run.wait()
    return scenes


def font(size, bold=False):
    name = "Arial Bold.ttf" if bold else "Arial.ttf"
    for path in (f"/System/Library/Fonts/Supplemental/{name}", "DejaVuSans-Bold.ttf"):
        try:
            return ImageFont.truetype(path, size * 2)
        except OSError:
            continue
    return ImageFont.load_default(size * 2)


def draw(t, x, v, y, gap, answer):
    image = Image.new("RGB", (W * 2, H * 2), "#7fb069")
    pen = ImageDraw.Draw(image)

    def box(shape, a, b, c, d, **style):
        getattr(pen, shape)([a * 2, b * 2, c * 2, d * 2], **style)

    for k in range(0, W, 80):
        box("rectangle", k, 0, k + 40, H - BAR, fill="#86b870")
    front = x * PX
    box("rectangle", 0, LANE - 30, front - 34, LANE + 30, fill="#a5cf8d")
    if gap < REACH:
        box("rectangle", front, LANE - 1, front + gap * PX, LANE + 1, fill="#ffffff")
        pen.text(((front + gap * PX / 2) * 2, (LANE - 56) * 2), f"{gap:.1f} m", "white", font(14, True), "ma")
    box("rounded_rectangle", front - 74, LANE - 30, front, LANE + 30, radius=28, fill="#2f3640")
    box("rounded_rectangle", front - 60, LANE - 18, front - 18, LANE + 18, radius=18, fill="#f39c12")
    for wheel in (LANE - 35, LANE + 25):
        box("rounded_rectangle", front - 66, wheel, front - 40, wheel + 10, radius=6, fill="#15181c")
    cx, cy = CHILD_X * PX, LANE + y
    box("ellipse", cx - 13, cy - 24, cx + 13, cy + 24, fill="#d64550")
    box("ellipse", cx - 11, cy - 11, cx + 11, cy + 11, fill="#5b3a29")
    go = answer["decision"] == "proceed"
    box("rectangle", 0, H - BAR, W, H, fill="#1e8e4e" if go else "#c0392b")
    pen.text((48, (H - BAR / 2) * 2), "PROCEED" if go else "STOP", "white", font(30, True), "lm")
    reason = "a person allowed it" if abs(t - APPROVE) < 0.9 and go else WORDS.get(answer["reason"], answer["reason"])
    pen.text((460, (H - BAR / 2) * 2), reason, "white", font(20), "lm")
    pen.text(((W - 24) * 2, (H - BAR / 2) * 2), f"{v:.1f} m/s", "white", font(20, True), "rm")
    return image.resize((W, H), Image.LANCZOS)


if __name__ == "__main__":
    scenes = simulate(sys.argv[1])
    frames = [draw(*scene).quantize(64, dither=Image.Dither.NONE) for scene in scenes]
    out = Path(__file__).with_name("guard.gif")
    frames[0].save(out, save_all=True, append_images=frames[1:], duration=100, loop=0, optimize=True)
    for t, x, v, _, gap, answer in scenes:
        print(f"{t:.1f} x={x:.2f} v={v:.2f} gap={gap:.2f} {answer['decision']} {answer['reason']}")
