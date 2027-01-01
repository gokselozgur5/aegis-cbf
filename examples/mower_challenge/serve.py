"""Serve the synthetic mower replay and its source events."""

import argparse
import json
import math
import os
import platform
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
ASSETS = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/style.css": ("style.css", "text/css; charset=utf-8"),
    "/replay.js": ("replay.js", "text/javascript; charset=utf-8"),
}


class ReplayServer(ThreadingHTTPServer):
    def __init__(self, address: tuple[str, int], rust_guard: Path | None = None):
        self.approaches = json.dumps(approach_events(rust_guard)).encode()
        super().__init__(address, ReplayHandler)


class ReplayHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/api/events":
            data = json.dumps(scenario_events()).encode()
            content_type = "application/json"
        elif self.path == "/api/approaches":
            data = self.server.approaches
            content_type = "application/json"
        elif self.path in ASSETS:
            filename, content_type = ASSETS[self.path]
            data = (WEB / filename).read_bytes()
        else:
            self.send_error(404)
            return

        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8000)
    parser.add_argument("--rust-guard", type=Path, help="trusted local mower_guard executable")
    args = parser.parse_args()
    with ReplayServer((args.host, args.port), args.rust_guard) as server:
        print(f"Listening on http://{args.host}:{server.server_port}", flush=True)
        server.serve_forever()
