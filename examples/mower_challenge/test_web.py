import json
import shutil
import subprocess
import threading
import unittest
from http.client import HTTPConnection
from pathlib import Path
from unittest.mock import patch

from approaches import approach_events
from demo import scenario_events
from serve import ReplayServer


class ReplayHttpTests(unittest.TestCase):
    def setUp(self):
        patcher = patch("serve.approach_events", wraps=approach_events)
        self.compute = patcher.start()
        self.addCleanup(patcher.stop)
        self.server = ReplayServer(("127.0.0.1", 0))
        self.worker = threading.Thread(target=lambda: self.server.serve_forever(poll_interval=0.01))
        self.worker.start()
        self.addCleanup(self.worker.join)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def request(self, method, path):
        connection = HTTPConnection("127.0.0.1", self.server.server_port, timeout=3)
        try:
            connection.request(method, path)
            response = connection.getresponse()
            return response.status, response.getheader("Content-Type"), response.read()
        finally:
            connection.close()

    def test_web_uses_the_same_events_as_the_command_line(self):
        status, content_type, body = self.request("GET", "/api/events")
        self.assertEqual(status, 200)
        self.assertEqual(content_type, "application/json")
        self.assertEqual(json.loads(body), scenario_events())

    def test_approaches_are_precomputed_and_read_only(self):
        expected = approach_events()
        for _ in range(2):
            status, content_type, body = self.request("GET", "/api/approaches")
            self.assertEqual((status, content_type), (200, "application/json"))
            self.assertEqual(json.loads(body), expected)
        self.assertEqual(self.request("GET", "/api/approaches?rust-guard=untrusted")[0], 404)
        self.assertEqual(self.request("POST", "/api/approaches")[0], 501)
        self.compute.assert_called_once_with(None)

    def test_explicit_guard_path_is_used_at_startup(self):
        with patch("serve.approach_events", return_value=approach_events()) as compute:
            with ReplayServer(("127.0.0.1", 0), Path("mower_guard")) as server:
                self.assertEqual(json.loads(server.approaches), approach_events())
            compute.assert_called_once_with(Path("mower_guard"))

    def test_only_replay_assets_and_events_are_served(self):
        for route, media_type in (
            ("/", "text/html"),
            ("/style.css", "text/css"),
            ("/replay.js", "text/javascript"),
        ):
            status, content_type, body = self.request("GET", route)
            self.assertEqual(status, 200)
            self.assertTrue(content_type.startswith(media_type))
            self.assertTrue(body)
        self.assertEqual(self.request("GET", "/serve.py")[0], 404)
        self.assertEqual(self.request("POST", "/api/events")[0], 501)

    def test_incident_decisions_precede_operator_rehearsal(self):
        _, _, page = self.request("GET", "/")
        hold = page.index(b'id="hold"')
        for panel in (b"baseline", b"guarded", b"guard-alert"):
            self.assertLess(page.index(b'id="' + panel + b'"'), hold)

    @unittest.skipUnless(shutil.which("node"), "Node is required to exercise replay JavaScript")
    def test_rehearsal_uses_endpoint_and_preserves_hold_until_reset(self):
        _, _, page = self.request("GET", "/")
        _, _, script = self.request("GET", "/replay.js")
        for control in (b"approach", b"hold", b"evaluate", b"reset-rehearsal"):
            self.assertIn(b'id="' + control + b'"', page)

        harness = """
const assert = require("node:assert/strict");
const vm = require("node:vm");
const controls = new Map();
const requests = [];
const data = JSON.parse(process.argv[1]);
const expected = process.argv[2];
vm.runInNewContext(require("node:fs").readFileSync(0, "utf8"), {
  document: {querySelector(id) {
    const control = {disabled: true, value: "clear", textContent: "", dataset: {},
      addEventListener(event, action) { this[event] = () => { if (!this.disabled) action(); }; }};
    controls.set(id, control);
    return control;
  }},
  fetch(...args) {
    requests.push(args);
    if (args[0] === "/api/events") return new Promise(() => {});
    return Promise.resolve({ok: true, json: async () => data});
  },
});
const approach = controls.get("#approach");
const hold = controls.get("#hold");
const evaluate = controls.get("#evaluate");
const reset = controls.get("#reset-rehearsal");
const status = controls.get("#rehearsal-status");

setImmediate(() => {
if (expected === "unavailable") {
  assert.equal(evaluate.disabled, true);
  evaluate.click();
  assert.match(status.textContent, /unavailable/i);
  return;
}
hold.click();
assert.match(status.textContent, /hold latched/i);
evaluate.click();
assert.match(status.textContent, /inhibited.*operator hold/i);
approach.value = "frozen";
approach.change();
assert.match(status.textContent, /hold latched/i);
evaluate.click();
assert.match(status.textContent, /reading_not_after_approval/);
assert.match(status.textContent, /operator hold/i);
reset.click();
assert.match(status.textContent, /no decision/i);
approach.value = "clear";
approach.change();
evaluate.click();
assert.match(status.textContent, data[0].allowed ? /would allow/i : /STOP/);
assert.match(status.textContent, new RegExp(expected));
assert.deepEqual(requests, [["/api/events"], ["/api/approaches"]]);
});
"""
        rows = approach_events()
        clear, *other = rows
        rust = {**clear, "backend": "rust", "reason": "rust_permitted"}
        solver = {"requested_mps": 0.5, "filtered_mps": 0.5, "status": "optimal"}
        cases = [
            (rows, "Python.*motion_simulated"),
            ([{**rust, **solver}, *other], "Rust.*rust_permitted.*0.50"),
            ([{**rust, "allowed": False, "reason": "rust_guard_unavailable"}, *other],
             "Rust denied.*rust_guard_unavailable"),
            ([{**rust, "allowed": False, "reason": "rust_guard_invalid_output"}, *other],
             "Rust denied.*rust_guard_invalid_output"),
            ([], "unavailable"),
            (rows[:-1], "unavailable"),
            ([{**clear, "allowed": "true"}, *other], "unavailable"),
            ([rust, *other], "unavailable"),
            ([{**rust, **solver, "reason": "rust_guard_unavailable",
               "status": "fallback", "filtered_mps": 0}, *other], "unavailable"),
            ([{**rust, **solver, "filtered_mps": 0.2}, *other], "unavailable"),
            ([{**clear, "reason": "person_in_path"}, *other], "unavailable"),
            ([{**clear, "distance_mm": -1}, *other], "unavailable"),
            ([{**clear, "sampled_at_ms": 0}, *other], "unavailable"),
            ([clear, other[0], {**other[1], "allowed": True, "reason": "motion_simulated"},
              other[2]], "unavailable"),
        ]
        for payload, expected in cases:
            with self.subTest(expected=expected, clear=payload[:1]):
                subprocess.run(
                    ["node", "-e", harness, json.dumps(payload), expected],
                    input=script, check=True, timeout=5,
                )
