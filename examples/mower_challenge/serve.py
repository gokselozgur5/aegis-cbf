"""Serve the synthetic mower replay and its source events."""

import argparse
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from demo import scenario_events

WEB = Path(__file__).resolve().with_name("web")
ASSETS = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/style.css": ("style.css", "text/css; charset=utf-8"),
    "/replay.js": ("replay.js", "text/javascript; charset=utf-8"),
}


class ReplayHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/api/events":
            data = json.dumps(scenario_events()).encode()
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
    args = parser.parse_args()
    with ThreadingHTTPServer((args.host, args.port), ReplayHandler) as server:
        print(f"Listening on http://{args.host}:{server.server_port}", flush=True)
        server.serve_forever()
