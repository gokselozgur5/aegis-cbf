"""Serve the synthetic mower replay and its source events."""

import argparse
import json
import math
import os
import platform
import re
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from approaches import approach_events
from demo import scenario_events

BIN = Path(__file__).resolve().with_name("bin")
WEB = Path(__file__).resolve().with_name("web")


def _guard_program() -> str:
    named = os.environ.get("AEGIS_GUARD")
    if named:
        return named
    system, cpu = platform.system().lower(), platform.machine().lower()
    cpu = {"amd64": "x86_64", "arm64": "aarch64"}.get(cpu, cpu)
    return str(BIN / f"aegis-guard-{system}-{cpu}{'.exe' if system == 'windows' else ''}")


def _num(val: object) -> float | None:
    if isinstance(val, (int, float)) and not isinstance(val, bool) and math.isfinite(float(val)):
        return float(val)
    return None


def _left_on_slope(level_mps2: float, downhill_deg: float) -> float:
    angle = max(0.0, downhill_deg) * math.pi / 180.0
    return level_mps2 * (1.0 - angle * angle / 2.0) - 9.81 * angle


def _machine_spec(wet_brake: object = None, tested_slope: object = None) -> dict | None:
    base = {"reach_m": 4.0, "top_speed_mps": 1.5, "steepest_deg": None}
    if wet_brake is None and tested_slope is None:
        return {**base, "args": ["mower"], "dry_mps2": 1.67, "wet_mps2": 1.5, "unk_mps2": 1.5}
    wb, ts = _num(wet_brake), _num(tested_slope)
    if wb is None or ts is None or not (0.0 < wb <= 9.81 and 0.0 < ts <= 25.0):
        return None
    if _left_on_slope(wb, ts) < 0.3:
        return None
    args = ["mower", f"wet_brake={wb}", f"tested_slope={ts}"]
    return {**base, "args": args, "dry_mps2": wb, "wet_mps2": wb, "unk_mps2": wb, "steepest_deg": ts}


def _unique_object(pairs: list[tuple[str, object]]) -> dict:
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate key")
    return obj


def _parse_json(raw: bytes) -> object:
    bad_const = lambda _: (_ for _ in ()).throw(ValueError("non-finite constant"))
    return json.loads(raw.decode("utf-8"), object_pairs_hook=_unique_object, parse_constant=bad_const)


def braking_envelope(frame: object, spec: dict) -> dict:
    sensors = frame.get("sensors") if type(frame) is dict else None
    planned = frame.get("planned_action") if type(frame) is dict else None
    s = sensors if type(sensors) is dict else {}
    p = planned if type(planned) is dict else {}
    rain = _num(s.get("rain_mm"))
    level = spec["dry_mps2"] if rain == 0.0 else (spec["unk_mps2"] if rain is None else spec["wet_mps2"])
    kind = p.get("type")
    pv = (_num(p.get("speed_mps")) or (0.3 if kind == "dock" else 0.0)) if kind in ("drive", "follow_lane", "dock") else 0.0
    mv = _num(s.get("speed_mps")) or 0.0
    speed, back = max(abs(pv), abs(mv)), pv < 0.0
    slope, tilt = _num(s.get("slope_deg")), _num(s.get("tilt_deg"))
    down = max(0.0, (slope if back else -slope) if slope is not None else (abs(tilt) if tilt is not None else 0.0))
    brake = _left_on_slope(level, down)
    age_ms = _num(s.get("last_update_ms"))
    age_s = max(0.0, (20.0 if age_ms is None else age_ms) / 1000.0)
    margin = 0.1 if (kind == "turn" and speed <= 0.3 and not back) else (0.0 if (kind == "dock" and speed <= 0.3) else 0.3)
    env = spec["reach_m"] if brake <= 0.01 else min(spec["reach_m"], margin + speed * (age_s + 0.2) + (speed * speed) / (2.0 * brake))
    return {"envelope_m": round(env, 4), "effective_brake_mps2": round(brake, 4), "margin_m": margin}


_VOICE_TAG_RE = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]|\[[^][]*\]|\([^()]*\)|\*[^*]*\*")


def _is_voice_stop(text: object) -> bool:
    return type(text) is str and "stop" in re.findall(r"[a-z]+", _VOICE_TAG_RE.sub(" ", text.replace("\r", " ")).lower())


def _clean_voice_frame(frame: object) -> object:
    sensors = frame.get("sensors") if type(frame) is dict else None
    if type(sensors) is not dict or type(sensors.get("voice_transcript")) is not str:
        return frame
    next_s = {k: v for k, v in sensors.items() if k != "voice_transcript"}
    if _is_voice_stop(sensors["voice_transcript"]):
        next_s["voice_transcript"] = "stop"
    return {**frame, "sensors": next_s}


def _log_entry(frame: object, out: dict) -> dict:
    d = frame if type(frame) is dict else {}
    s = d.get("sensors") if type(d.get("sensors")) is dict else {}
    p = d.get("planned_action") if type(d.get("planned_action")) is dict else {}
    t_val, sv = _num(d.get("t_ms")), _num(s.get("speed_mps"))
    t_ms = int(t_val) if (t_val is not None and t_val.is_integer()) else t_val
    speed = sv if sv is not None else _num(p.get("speed_mps"))
    return {"t_ms": t_ms, "decision": out["decision"], "reason": out["reason"],
            "speed_mps": speed, "forward_clearance_m": _num(s.get("forward_clearance_m"))}


class LiveGuardSession:
    def __init__(self, program: str | Path | None = None, log_path: str | Path | None = None):
        self._program = str(program) if program is not None else _guard_program()
        self._log_path = Path(log_path) if log_path is not None else None
        self._log: list[dict] = []
        self._lock = threading.Lock()
        self._proc: subprocess.Popen | None = None
        self._spec = _machine_spec()
        self._last_t_ms: float | None = None
        self._voice_latched = False
        self._last_ans = {"decision": "proceed", "reason": "clear", **braking_envelope(None, self._spec)}

    def entries(self) -> list[dict]:
        with self._lock:
            return list(self._log)

    def _record_unlocked(self, frame: object, out: dict) -> dict:
        entry = _log_entry(frame, out)
        self._log.append(entry)
        if self._log_path is not None:
            self._log_path.parent.mkdir(parents=True, exist_ok=True)
            with self._log_path.open("a", encoding="utf-8") as fh:
                fh.write(json.dumps(entry, separators=(",", ":"), allow_nan=False) + "\n")
        return out

    def _close_unlocked(self) -> None:
        self._last_t_ms = None
        self._voice_latched = False
        if self._proc is not None:
            self._proc.kill()
            self._proc.communicate()
            self._proc = None

    def close(self) -> None:
        with self._lock:
            self._close_unlocked()

    def _ensure_unlocked(self) -> bool:
        if self._proc is None or self._proc.poll() is not None:
            self._close_unlocked()
            try:
                self._proc = subprocess.Popen(
                    [self._program, *self._spec["args"]],
                    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                )
            except OSError:
                return False
        return True

    def reset(self, spec: dict) -> dict:
        with self._lock:
            self._close_unlocked()
            self._spec = spec
            self._last_ans = {"decision": "proceed", "reason": "clear", **braking_envelope(None, spec)}
            self._log.clear()
            if self._log_path is not None:
                self._log_path.parent.mkdir(parents=True, exist_ok=True)
                self._log_path.write_bytes(b"")
            ok = self._ensure_unlocked()
            machine = {k: v for k, v in spec.items() if k != "args"}
            return {"status": "reset" if ok else "guard_unavailable", "profile": "mower", "machine": machine}

    def _exchange_unlocked(self, line: str, env: dict) -> dict:
        if not self._ensure_unlocked():
            return {"decision": "stop", "reason": "guard_unavailable", **env}
        try:
            self._proc.stdin.write(line.encode("utf-8") + b"\n")
            self._proc.stdin.flush()
            ans = _parse_json(self._proc.stdout.readline())
            if type(ans) is dict and ans.get("decision") in ("proceed", "stop") and type(ans.get("reason")) is str:
                dec, rsn = ans["decision"], ans["reason"]
                self._voice_latched = False if dec == "proceed" else (self._voice_latched or rsn == "voice_stop")
                rsn = "voice_stop" if (self._voice_latched and rsn == "waiting_for_person") else rsn
                self._last_ans = {"decision": dec, "reason": rsn, **env}
                return dict(self._last_ans)
        except (OSError, UnicodeDecodeError, ValueError, TypeError, RecursionError):
            pass
        self._close_unlocked()
        return {"decision": "stop", "reason": "guard_unavailable", **env}

    def on_frame(self, raw: bytes) -> dict:
        try:
            frame = _clean_voice_frame(_parse_json(raw))
            line = json.dumps(frame, separators=(",", ":"), allow_nan=False) if type(frame) is dict else "unreadable"
        except (UnicodeDecodeError, ValueError, TypeError, RecursionError):
            frame, line = None, "unreadable"
        with self._lock:
            t_val = _num(frame.get("t_ms")) if type(frame) is dict else None
            if t_val is not None:
                self._last_t_ms = t_val
            return self._record_unlocked(frame, self._exchange_unlocked(line, braking_envelope(frame, self._spec)))

    def on_voice(self, raw: bytes) -> tuple[int, dict]:
        try:
            payload = _parse_json(raw)
        except (UnicodeDecodeError, ValueError, TypeError, RecursionError):
            payload = None
        if type(payload) is not dict:
            return 400, {"error": "invalid_voice_payload"}
        sensors = payload.get("sensors")
        text = payload["voice_transcript"] if "voice_transcript" in payload else (sensors.get("voice_transcript") if type(sensors) is dict else None)
        if type(text) is not str:
            return 400, {"error": "invalid_voice_payload"}
        with self._lock:
            if not _is_voice_stop(text):
                return 200, {"triggered": False, **self._last_ans}
            t_ms = -0.001 if self._last_t_ms is None else round(self._last_t_ms + 0.001, 6)
            self._last_t_ms = t_ms
            line = json.dumps({"t_ms": t_ms, "planned_action": {"type": "beep"}, "sensors": {"voice_transcript": "stop"}}, separators=(",", ":"))
            env = {k: self._last_ans[k] for k in ("envelope_m", "effective_brake_mps2", "margin_m")}
            return 200, {"triggered": True, **self._exchange_unlocked(line, env)}


MAX_BODY_BYTES = 65536
ASSETS = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/style.css": ("style.css", "text/css; charset=utf-8"),
    "/replay.js": ("replay.js", "text/javascript; charset=utf-8"),
    "/live.js": ("live.js", "text/javascript; charset=utf-8"),
}


class ReplayServer(ThreadingHTTPServer):
    def __init__(
        self,
        address: tuple[str, int],
        rust_guard: Path | None = None,
        live_guard: Path | None = None,
        log_path: Path | str | None = None,
    ):
        self.approaches = json.dumps(approach_events(rust_guard)).encode()
        self.live = LiveGuardSession(live_guard, log_path=log_path)
        super().__init__(address, ReplayHandler)

    def server_close(self) -> None:
        self.live.close()
        super().server_close()


class ReplayHandler(BaseHTTPRequestHandler):
    def _send_bytes(self, status: int, content_type: str, data: bytes) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(data)

    def _send_json(self, status: int, payload: object) -> None:
        self._send_bytes(status, "application/json", json.dumps(payload, allow_nan=False).encode())

    def do_GET(self):
        if self.path == "/api/events":
            self._send_bytes(200, "application/json", json.dumps(scenario_events()).encode())
        elif self.path == "/api/approaches":
            self._send_bytes(200, "application/json", self.server.approaches)
        elif self.path == "/api/live/log":
            self._send_json(200, self.server.live.entries())
        elif self.path in ASSETS:
            filename, content_type = ASSETS[self.path]
            self._send_bytes(200, content_type, (WEB / filename).read_bytes())
        else:
            self.send_error(404)

    def do_POST(self):
        if self.path not in ("/api/live/reset", "/api/live/frame", "/api/live/voice-stop"):
            self.send_error(501 if (self.path in ("/api/events", "/api/approaches", "/api/live/log") or self.path in ASSETS) else 404)
            return
        raw_len = self.headers.get("Content-Length", "0").strip()
        if self.headers.get("Transfer-Encoding") or not raw_len.isdigit():
            self.close_connection = True
            self._send_json(400, {"error": "invalid_content_length"})
            return
        length = int(raw_len)
        if length > MAX_BODY_BYTES:
            self.close_connection = True
            self._send_json(413, {"error": "payload_too_large"})
            return
        body = self.rfile.read(length) if length else b""
        if self.path == "/api/live/frame":
            self._send_json(200, self.server.live.on_frame(body))
            return
        if self.path == "/api/live/voice-stop":
            status, res = self.server.live.on_voice(body)
            self._send_json(status, res)
            return
        try:
            cfg = _parse_json(body) if body.strip() else {}
        except (UnicodeDecodeError, ValueError, TypeError, RecursionError):
            cfg = None
        if type(cfg) is not dict or not set(cfg).issubset({"wet_brake", "tested_slope"}):
            self._send_json(400, {"error": "invalid_reset_payload"})
            return
        spec = _machine_spec(cfg.get("wet_brake"), cfg.get("tested_slope"))
        if spec is None:
            self._send_json(400, {"error": "invalid_calibration"})
            return
        self._send_json(200, self.server.live.reset(spec))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8000)
    parser.add_argument("--rust-guard", type=Path, help="trusted local mower_guard executable")
    parser.add_argument("--log-path", type=Path, help="optional JSONL path for live session replay log")
    args = parser.parse_args()
    with ReplayServer((args.host, args.port), args.rust_guard, log_path=args.log_path) as server:
        print(f"Listening on http://{args.host}:{server.server_port}", flush=True)
        server.serve_forever()
