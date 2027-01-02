import json
import shutil
import subprocess
import tempfile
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


_NODE_WAIT_FOR = """
let inflight = 0, settled = 0;
const trackedFetch = async (p, opts) => {
  inflight++;
  try {
    const res = await fetch(process.argv[1] + p, opts);
    const text = await res.text();
    return { ok: res.ok, status: res.status, json: async () => JSON.parse(text) };
  } finally {
    setImmediate(() => { inflight--; settled++; });
  }
};
const waitFor = async (predicate, timeoutMs = 1500) => {
  const deadline = Date.now() + timeoutMs;
  while (!predicate()) {
    if (Date.now() >= deadline) throw new Error(`waitFor timed out after ${timeoutMs}ms: ${predicate}`);
    await new Promise((r) => setTimeout(r, 5));
  }
};
const act = async (fn, predicate = () => true, timeoutMs = 1500) => {
  const before = settled;
  fn();
  await waitFor(() => settled > before && inflight === 0 && predicate(), timeoutMs);
};
"""


class LiveSandboxHttpTests(unittest.TestCase):
    def setUp(self):
        self.server = ReplayServer(("127.0.0.1", 0))
        self.worker = threading.Thread(target=lambda: self.server.serve_forever(poll_interval=0.01))
        self.worker.start()
        self.addCleanup(self.worker.join)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def get(self, path: str, port: int | None = None):
        conn = HTTPConnection("127.0.0.1", port or self.server.server_port, timeout=3)
        try:
            conn.request("GET", path); resp = conn.getresponse()
            return resp.status, json.loads(resp.read())
        finally:
            conn.close()

    def post(self, path: str, body: bytes = b"", headers: dict | None = None, port: int | None = None):
        conn = HTTPConnection("127.0.0.1", port or self.server.server_port, timeout=3)
        try:
            hdrs = {"Content-Type": "application/json", "Content-Length": str(len(body)), **(headers or {})}
            conn.request("POST", path, body=body, headers=hdrs)
            resp = conn.getresponse()
            return resp.status, json.loads(resp.read())
        finally:
            conn.close()

    def frame(self, t_ms: int, approval: dict | None = None, **sensors) -> dict:
        base = {"forward_clearance_m": 3.5, "rear_clearance_m": 3.5, "side_clearance_m": 2.0, "speed_mps": 1.0,
                "slope_deg": 0.0, "tilt_deg": 0.0, "rain_mm": 0.0, "last_update_ms": 20.0, "estop_pressed": False,
                "estop_reset_valid": False, "blade_zone_clear": True, **sensors}
        payload = {"t_ms": t_ms, "sensors": base, "planned_action": {"type": "drive", "speed_mps": 1.0}}
        if approval is not None:
            payload["approval"] = approval
        return self.post("/api/live/frame", json.dumps(payload).encode())[1]

    def test_live_clear_drive_child_veto_and_human_safety_bond(self):
        self.assertEqual(self.post("/api/live/reset", b"{}")[0], 200)
        clear = self.frame(100)
        self.assertEqual((clear["decision"], clear["reason"], round(clear["envelope_m"], 3)), ("proceed", "clear", 0.819))
        self.assertEqual(self.frame(200, forward_clearance_m=0.81)["reason"], "too_close")
        self.assertEqual(self.frame(300, forward_clearance_m=3.5, speed_mps=0.0)["reason"], "waiting_for_person")
        remote = self.frame(400, approval={"issued_t_ms": 390, "source": "remote", "action": "drive"}, speed_mps=0.0)
        self.assertEqual((remote["decision"], remote["reason"]), ("stop", "waiting_for_person"))
        local = self.frame(500, approval={"issued_t_ms": 490, "source": "machine", "action": "drive"}, speed_mps=0.0)
        self.assertEqual((local["decision"], local["reason"]), ("proceed", "clear"))

    def test_estop_latch_requires_physical_reset_rising_edge(self):
        self.post("/api/live/reset", b"{}")
        self.assertEqual(self.frame(100)["decision"], "proceed")
        self.assertEqual(self.frame(200, estop_pressed=True)["reason"], "stop_button")
        held = self.frame(300, approval={"issued_t_ms": 290, "source": "machine", "action": "drive"}, speed_mps=0.0)
        self.assertEqual((held["decision"], held["reason"]), ("stop", "stop_button"))
        self.assertEqual(self.frame(400, estop_pressed=True, estop_reset_valid=True, speed_mps=0.0)["reason"], "stop_button")
        self.assertEqual(self.frame(500, estop_pressed=False, estop_reset_valid=False, speed_mps=0.0)["reason"], "stop_button")
        self.assertEqual(self.frame(600, estop_pressed=False, estop_reset_valid=True, speed_mps=0.0)["decision"], "proceed")

    def test_voice_stop_endpoint_and_frame_latch_until_physical_clear(self):
        self.post("/api/live/reset", b"{}")
        self.assertEqual(self.frame(100)["decision"], "proceed")
        t_ms = 100
        for noise in ("[Music]", "[BLANK_AUDIO]", "Star.", "top.", "stopping", "(coughs)", "*starts*"):
            code, res = self.post("/api/live/voice-stop", json.dumps({"sensors": {"voice_transcript": noise}}).encode())
            self.assertEqual((code, res["triggered"], res["decision"], res["reason"]), (200, False, "proceed", "clear"), noise)
            t_ms += 100
            ans = self.frame(t_ms, forward_clearance_m=4.0, voice_transcript=noise)
            self.assertEqual((ans["decision"], ans["reason"]), ("proceed", "clear"), noise)
        bridged = {"t_ms": 100, "planned_action": {"type": "beep"}, "sensors": {"voice_transcript": "stop"}}
        code, hit = self.post("/api/live/voice-stop", json.dumps(bridged).encode())
        self.assertEqual((code, hit["triggered"], hit["decision"], hit["reason"]), (200, True, "stop", "voice_stop"))
        held = self.frame(t_ms + 100, speed_mps=0.0)
        self.assertEqual((held["decision"], held["reason"]), ("stop", "voice_stop"))
        remote = self.frame(t_ms + 200, approval={"issued_t_ms": t_ms + 190, "source": "remote", "action": "drive"}, speed_mps=0.0)
        self.assertEqual((remote["decision"], remote["reason"]), ("stop", "voice_stop"))
        cleared = self.frame(t_ms + 300, approval={"issued_t_ms": t_ms + 290, "source": "machine", "action": "drive"}, speed_mps=0.0)
        self.assertEqual((cleared["decision"], cleared["reason"]), ("proceed", "clear"))
        inline = self.frame(t_ms + 400, voice_transcript="\r\x1b[2K Stop!")
        self.assertEqual((inline["decision"], inline["reason"]), ("stop", "voice_stop"))
        self.assertEqual(self.frame(t_ms + 500, speed_mps=0.0)["reason"], "voice_stop")
        self.assertEqual(self.frame(t_ms + 600, estop_reset_valid=True, speed_mps=0.0)["decision"], "proceed")
        for bad in (b"{", b"[]", b"{}", b'{"voice_transcript":5}', b'{"sensors":{"voice_transcript":null}}'):
            self.assertEqual(self.post("/api/live/voice-stop", bad)[0], 400, bad)

    def test_frozen_range_slope_envelope_and_calibration(self):
        status, cal = self.post("/api/live/reset", json.dumps({"wet_brake": 2.5, "tested_slope": 12.0}).encode())
        self.assertEqual((status, cal["machine"]["steepest_deg"]), (200, 12.0))
        outcomes = [self.frame(100 * i, forward_clearance_m=2.4) for i in range(1, 7)]
        self.assertEqual([r["decision"] for r in outcomes[:5]], ["proceed"] * 5)
        self.assertEqual((outcomes[5]["decision"], outcomes[5]["reason"]), ("stop", "frozen_range"))
        self.post("/api/live/reset", b"{}")
        wet_slope = self.frame(100, slope_deg=-6.0, rain_mm=1.0)
        self.assertEqual(wet_slope["decision"], "proceed")
        self.assertGreater(wet_slope["envelope_m"], 1.55)
        self.assertEqual(self.frame(200, slope_deg=-10.0, rain_mm=1.0)["reason"], "too_steep")
        self.post("/api/live/reset", b"{}")
        self.assertEqual(self.frame(100, tilt_deg=26.0)["reason"], "tilted")

    def test_adversarial_live_payloads_and_invalid_resets(self):
        for bad in (b"{", b"[]", b'{"wet_brake":true,"tested_slope":10}', b'{"wet_brake":0.2,"tested_slope":20}',
                    b'{"wet_brake":2.0}', b'{"extra":1}', b'{"wet_brake":2.5,"wet_brake":2.5,"tested_slope":10}'):
            self.assertEqual(self.post("/api/live/reset", bad)[0], 400, bad)
        self.post("/api/live/reset", b"{}")
        self.assertEqual(self.frame(100)["decision"], "proceed")
        for raw in (b'{"t_ms":200,"t_ms":200}', b'{"t_ms":NaN}', b"\xff", b"[]"):
            ans = self.post("/api/live/frame", raw)[1]
            self.assertEqual((ans["decision"], ans["reason"]), ("stop", "unreadable"), raw)
        self.assertEqual(self.frame(300, speed_mps=0.0)["reason"], "waiting_for_person")
        self.assertEqual(self.post("/api/live/frame", b"{}", {"Content-Length": "-1"})[0], 400)
        self.assertEqual(self.post("/api/live/frame", b"{}", {"Content-Length": "70000"})[0], 413)
        conn = HTTPConnection("127.0.0.1", self.server.server_port, timeout=3)
        conn.request("POST", "/api/live/unknown", body=b"{}", headers={"Content-Length": "2"})
        self.assertEqual(conn.getresponse().status, 404)
        conn.close()

    def test_live_log_endpoint_jsonl_persistence_and_clean_reset(self):
        self.assertEqual(self.get("/api/live/log"), (200, []))
        self.frame(100)
        self.frame(200, forward_clearance_m=0.81)
        self.frame(300, forward_clearance_m=3.5, speed_mps=0.0)
        self.post("/api/live/frame", b"[]")
        expected = [
            {"t_ms": 100, "decision": "proceed", "reason": "clear", "speed_mps": 1.0, "forward_clearance_m": 3.5},
            {"t_ms": 200, "decision": "stop", "reason": "too_close", "speed_mps": 1.0, "forward_clearance_m": 0.81},
            {"t_ms": 300, "decision": "stop", "reason": "waiting_for_person", "speed_mps": 0.0, "forward_clearance_m": 3.5},
            {"t_ms": None, "decision": "stop", "reason": "unreadable", "speed_mps": None, "forward_clearance_m": None},
        ]
        self.assertEqual(self.get("/api/live/log"), (200, expected))
        conn = HTTPConnection("127.0.0.1", self.server.server_port, timeout=3)
        conn.request("POST", "/api/live/log", body=b"{}", headers={"Content-Length": "2"})
        self.assertEqual(conn.getresponse().status, 501); conn.close()
        self.assertEqual((self.post("/api/live/reset", b"{}")[0], self.get("/api/live/log")), (200, (200, [])))
        with tempfile.TemporaryDirectory() as tmp:
            log_file = Path(tmp) / "logs" / "session.jsonl"
            srv = ReplayServer(("127.0.0.1", 0), log_path=log_file)
            th = threading.Thread(target=lambda: srv.serve_forever(poll_interval=0.01))
            th.start()
            try:
                raw = json.dumps({"t_ms": 25, "sensors": {"forward_clearance_m": 3.2, "rear_clearance_m": 3.5,
                    "side_clearance_m": 2.0, "speed_mps": 0.8, "last_update_ms": 20.0, "blade_zone_clear": True},
                    "planned_action": {"type": "drive", "speed_mps": 0.8}}).encode()
                self.post("/api/live/frame", raw, port=srv.server_port)
                lines = [json.loads(line) for line in log_file.read_text(encoding="utf-8").splitlines()]
                self.assertEqual(lines, [{"t_ms": 25, "decision": "proceed", "reason": "clear", "speed_mps": 0.8, "forward_clearance_m": 3.2}])
                self.assertEqual(self.get("/api/live/log", port=srv.server_port), (200, lines))
                self.post("/api/live/reset", b"{}", port=srv.server_port)
                self.assertEqual((log_file.read_text(encoding="utf-8"), self.get("/api/live/log", port=srv.server_port)[1]), ("", []))
            finally:
                srv.shutdown(); srv.server_close(); th.join()

    @unittest.skipUnless(shutil.which("node"), "Node is required to exercise live sandbox JavaScript")
    def test_live_js_sandbox_interacts_with_real_rust_guard(self):
        conn = HTTPConnection("127.0.0.1", self.server.server_port, timeout=3)
        conn.request("GET", "/"); page = conn.getresponse().read().decode()
        conn.request("GET", "/live.js"); script = conn.getresponse().read()
        conn.close()
        for token in ("Freeze Range Sensor (Miimo Recall)", "Remote Cloud / Phone Resume",
                      "Approve at Machine / Physical Reset", "Physical E-Stop", 'id="lawn-svg"'):
            self.assertIn(token, page)
        harness = _NODE_WAIT_FOR + """
const assert = require("node:assert/strict"), vm = require("node:vm");
const els = new Map();
const defaults = {"#ctrl-speed": "0.80", "#ctrl-slope": "0", "#ctrl-tilt": "0", "#ctrl-rain": "0", "#actor-kind": "child", "#cal-wet-brake": "", "#cal-tested-slope": ""};
const getEl = (id) => {
  if (!els.has(id)) els.set(id, { value: defaults[id] ?? "", checked: false, hidden: false, textContent: "", attrs: {}, dataset: {},
    setAttribute(k, v) { this.attrs[k] = String(v); }, getBoundingClientRect: () => ({ left: 0, top: 0, width: 600, height: 240 }),
    addEventListener(ev, fn) { this[ev] = fn; } });
  return els.get(id);
};
vm.runInNewContext(require("node:fs").readFileSync(0, "utf8"), {
  document: { querySelector: getEl }, setInterval: () => 1, clearInterval() {},
  fetch: trackedFetch,
});
(async () => {
  await waitFor(() => settled >= 2 && inflight === 0 && els.get("#btn-loop").textContent === "Pause 10 Hz");
  els.get("#btn-loop").click();
  assert.equal(els.get("#hud-verdict").textContent, "PROCEED: clear");
  els.get("#lawn-svg").pointerdown({ clientX: 160, clientY: 120 });
  els.get("#lawn-svg").pointerup();
  await act(() => els.get("#btn-step").click(), () => els.get("#hud-verdict").textContent === "STOP: too_close");
  assert.equal(els.get("#hud-verdict").textContent, "STOP: too_close");
  els.get("#btn-clear-actor").click();
  await act(() => els.get("#btn-step").click(), () => els.get("#hud-verdict").textContent === "STOP: waiting_for_person");
  assert.equal(els.get("#hud-verdict").textContent, "STOP: waiting_for_person");
  await act(() => els.get("#btn-remote-resume").click(), () => /REFUSED BY RUST GUARD/.test(els.get("#bond-status").textContent));
  assert.match(els.get("#bond-status").textContent, /REFUSED BY RUST GUARD/);
  assert.equal(els.get("#hud-verdict").textContent, "STOP: waiting_for_person");
  await act(() => els.get("#btn-machine-approve").click(), () => els.get("#hud-verdict").textContent === "PROCEED: clear");
  assert.equal(els.get("#hud-verdict").textContent, "PROCEED: clear");
  await act(() => els.get("#btn-estop").click(), () => els.get("#hud-verdict").textContent === "STOP: stop_button");
  assert.equal(els.get("#hud-verdict").textContent, "STOP: stop_button");
  await act(() => els.get("#btn-estop").click(), () => /E-Stop button released/.test(els.get("#bond-status").textContent));
  await act(() => els.get("#btn-machine-approve").click(), () => els.get("#hud-verdict").textContent === "PROCEED: clear");
  assert.equal(els.get("#hud-verdict").textContent, "PROCEED: clear");
})().catch((e) => { console.error(e); process.exit(1); });
"""
        subprocess.run(["node", "-e", harness, f"http://127.0.0.1:{self.server.server_port}"], input=script, check=True, timeout=5)

    @unittest.skipUnless(shutil.which("node"), "Node is required to exercise live sandbox JavaScript")
    def test_live_js_hud_streams_voice_stop_until_physical_clear(self):
        conn = HTTPConnection("127.0.0.1", self.server.server_port, timeout=3)
        conn.request("GET", "/"); page = conn.getresponse().read().decode()
        conn.request("GET", "/live.js"); script = conn.getresponse().read()
        conn.close()
        for token in ('id="voice-transcript"', 'id="btn-voice-stop"', "Live Voice Stream (STT)"):
            self.assertIn(token, page)
        harness = _NODE_WAIT_FOR + """
const assert = require("node:assert/strict"), vm = require("node:vm");
const base = process.argv[1], els = new Map();
const defaults = {"#ctrl-speed": "0.80", "#ctrl-slope": "0", "#ctrl-tilt": "0", "#ctrl-rain": "0", "#actor-kind": "child", "#cal-wet-brake": "", "#cal-tested-slope": "", "#voice-transcript": "stop"};
const getEl = (id) => {
  if (!els.has(id)) els.set(id, { value: defaults[id] ?? "", checked: false, hidden: false, textContent: "", attrs: {}, dataset: {},
    setAttribute(k, v) { this.attrs[k] = String(v); }, getBoundingClientRect: () => ({ left: 0, top: 0, width: 600, height: 240 }),
    addEventListener(ev, fn) { this[ev] = fn; } });
  return els.get(id);
};
vm.runInNewContext(require("node:fs").readFileSync(0, "utf8"), {
  document: { querySelector: getEl }, setInterval: () => 1, clearInterval() {},
  fetch: trackedFetch,
});
(async () => {
  await waitFor(() => settled >= 2 && inflight === 0 && els.get("#btn-loop").textContent === "Pause 10 Hz");
  els.get("#btn-loop").click();
  for (const noise of ["[Music]", "[BLANK_AUDIO]", "Star.", "top."]) {
    els.get("#voice-transcript").value = noise;
    await act(() => els.get("#btn-voice-stop").click());
    assert.equal(els.get("#hud-verdict").textContent, "PROCEED: clear");
  }
  els.get("#voice-transcript").value = "stop";
  await act(() => els.get("#btn-voice-stop").click(), () => els.get("#hud-verdict").textContent === "STOP: voice_stop");
  assert.equal(els.get("#hud-verdict").textContent, "STOP: voice_stop");
  await act(() => els.get("#btn-step").click());
  assert.equal(els.get("#hud-verdict").textContent, "STOP: voice_stop");
  await act(() => els.get("#btn-remote-resume").click());
  assert.equal(els.get("#hud-verdict").textContent, "STOP: voice_stop");
  await act(() => els.get("#btn-machine-approve").click(), () => els.get("#hud-verdict").textContent === "PROCEED: clear");
  assert.equal(els.get("#hud-verdict").textContent, "PROCEED: clear");
  await fetch(base + "/api/live/voice-stop", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ t_ms: 100, planned_action: { type: "beep" }, sensors: { voice_transcript: "stop" } }) });
  await act(() => els.get("#btn-step").click(), () => els.get("#hud-verdict").textContent === "STOP: voice_stop");
  assert.equal(els.get("#hud-verdict").textContent, "STOP: voice_stop");
  await act(() => els.get("#btn-machine-approve").click(), () => els.get("#hud-verdict").textContent === "PROCEED: clear");
  assert.equal(els.get("#hud-verdict").textContent, "PROCEED: clear");
})().catch((e) => { console.error(e); process.exit(1); });
"""
        subprocess.run(["node", "-e", harness, f"http://127.0.0.1:{self.server.server_port}"], input=script, check=True, timeout=5)

    @unittest.skipUnless(shutil.which("node"), "Node is required to exercise live sandbox JavaScript")
    def test_live_js_configurable_10_to_40_hz_loop_populates_session_log(self):
        conn = HTTPConnection("127.0.0.1", self.server.server_port, timeout=3)
        conn.request("GET", "/"); page = conn.getresponse().read().decode()
        conn.request("GET", "/live.js"); script = conn.getresponse().read()
        conn.close()
        for opt in ('id="ctrl-hz"', 'value="10"', 'value="20"', 'value="25"', 'value="40"'):
            self.assertIn(opt, page)
        harness = _NODE_WAIT_FOR + """
const assert = require("node:assert/strict"), vm = require("node:vm");
const els = new Map(), timers = [];
const defaults = {"#ctrl-hz": "10", "#ctrl-speed": "0.80", "#ctrl-slope": "0", "#ctrl-tilt": "0", "#ctrl-rain": "0", "#actor-kind": "child"};
const getEl = (id) => {
  if (!els.has(id)) els.set(id, { value: defaults[id] ?? "", checked: false, hidden: false, textContent: "", attrs: {}, dataset: {},
    setAttribute(k, v) { this.attrs[k] = String(v); }, getBoundingClientRect: () => ({ left: 0, top: 0, width: 600, height: 240 }),
    addEventListener(ev, fn) { this[ev] = fn; } });
  return els.get(id);
};
vm.runInNewContext(require("node:fs").readFileSync(0, "utf8"), {
  document: { querySelector: getEl },
  setInterval: (fn, ms) => { timers.push({ fn, ms }); return timers.length; },
  clearInterval() {}, fetch: trackedFetch,
});
(async () => {
  await waitFor(() => settled >= 2 && inflight === 0 && timers.length > 0);
  assert.equal(timers.at(-1).ms, 100);
  assert.equal(els.get("#btn-loop").textContent, "Pause 10 Hz");
  els.get("#ctrl-hz").value = "40"; els.get("#ctrl-hz").change();
  assert.equal(timers.at(-1).ms, 25);
  assert.equal(els.get("#btn-loop").textContent, "Pause 40 Hz");
  assert.equal(els.get("#btn-step").textContent, "Step 25 ms");
  await timers.at(-1).fn(); await timers.at(-1).fn();
  assert.match(els.get("#bond-status").textContent, /40 Hz/);
  els.get("#btn-loop").click();
  const countAfterPause = timers.length;
  els.get("#ctrl-hz").value = "20"; els.get("#ctrl-hz").change();
  assert.equal(timers.length, countAfterPause);
  assert.equal(els.get("#btn-loop").textContent, "Run 20 Hz");
  assert.equal(els.get("#btn-step").textContent, "Step 50 ms");
})().catch((e) => { console.error(e); process.exit(1); });
"""
        subprocess.run(["node", "-e", harness, f"http://127.0.0.1:{self.server.server_port}"], input=script, check=True, timeout=5)
        status, log_entries = self.get("/api/live/log")
        self.assertEqual((status, [e["t_ms"] for e in log_entries]), (200, [100, 125, 150]))
        self.assertTrue(all(e["decision"] == "proceed" and e["forward_clearance_m"] == 4.0 for e in log_entries))
