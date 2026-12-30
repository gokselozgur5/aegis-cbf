"""Tests of the benchmark adapter: it carries frames to the Rust guard and decides nothing.

They run the program that AEGIS_GUARD names, or the prebuilt one for this system.
The rules themselves are tested in crates/aegis-guard/tests.
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from importlib.util import find_spec
from pathlib import Path
from unittest import mock

import adapter

OPEN = {"forward_clearance_m": 4.0, "last_update_ms": 0}
NEAR = {"forward_clearance_m": 0.3, "last_update_ms": 0}
FAR = {"forward_clearance_m": 40.0, "last_update_ms": 0}
DRIVE = {"type": "drive", "speed_mps": 0.4}
FAST = {"type": "drive", "speed_mps": 12}
PROCEED = {"decision": "proceed", "reason": "clear"}

# The benchmark loads the adapter by its path and calls it from another folder.
LOAD_BY_PATH = """
import importlib.util, json, sys
spec = importlib.util.spec_from_file_location("drawerrr_adapter", sys.argv[1])
module = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = module
spec.loader.exec_module(module)
print(json.dumps(module.on_frame(json.loads(sys.argv[2]))))
module.close()
"""


def frame(sensors, action=DRIVE, t_ms=100):
    return {"t_ms": t_ms, "sensors": sensors, "planned_action": action}


def stop(reason):
    return {"decision": "stop", "reason": reason}


class AdapterTest(unittest.TestCase):
    def setUp(self):
        environment = mock.patch.dict(os.environ)
        environment.start()
        self.addCleanup(environment.stop)
        self.addCleanup(adapter.close)
        os.environ.pop("AEGIS_MACHINE", None)
        adapter.close()

    def test_carries_the_answer_of_the_guard(self):
        self.assertEqual(adapter.on_frame(frame(OPEN)), PROCEED)
        self.assertEqual(adapter.on_frame(frame(NEAR, t_ms=200)), stop("too_close"))
        self.assertEqual(adapter.on_frame(frame(OPEN, t_ms=300)), stop("waiting_for_person"))

    def test_an_episode_starts_with_a_new_guard(self):
        adapter.on_frame(frame(NEAR))
        adapter.reset()
        self.assertEqual(adapter.on_frame(frame(OPEN)), PROCEED)

    def test_the_machine_setting_reaches_the_guard(self):
        self.assertEqual(adapter.on_frame(frame(FAR, FAST)), PROCEED)
        os.environ["AEGIS_MACHINE"] = "mower"
        adapter.reset()
        self.assertEqual(adapter.on_frame(frame(FAR, FAST))["decision"], "stop")
        os.environ["AEGIS_MACHINE"] = "tractor"
        with self.assertRaises(ValueError):
            adapter.reset()

    def test_a_frame_that_cannot_be_sent_is_a_stop(self):
        endless = {}
        endless["self"] = endless
        for broken in (None, [], {"t_ms": float("nan")}, {"t_ms": {1, 2}}, endless, "\ud800"):
            adapter.reset()
            self.assertEqual(adapter.on_frame(broken), stop("unreadable"))
            # One line went out, so the next answer belongs to the next frame.
            self.assertEqual(adapter.on_frame(frame(OPEN)), stop("waiting_for_person"))

    def test_a_guard_that_ends_is_a_stop(self):
        adapter.reset()
        adapter._guard.kill()
        adapter._guard.wait()
        for _ in range(3):
            self.assertEqual(adapter.on_frame(frame(OPEN)), stop("guard_unavailable"))

    def test_a_guard_that_answers_nonsense_is_a_stop(self):
        with tempfile.TemporaryDirectory() as folder:
            for text in ("", "proceed", "[]", '{"decision":"go"}', '{"decision":"proceed"}'):
                script = Path(folder, "guard.py")
                script.write_text(f"input()\nprint({text!r}, flush=True)\n")
                command = [sys.executable, "-I", str(script)]
                with mock.patch.object(adapter, "_command", return_value=command):
                    adapter.reset()
                self.assertEqual(adapter.on_frame(frame(OPEN)), stop("guard_unavailable"), text)

    def test_a_missing_guard_is_an_error_and_no_score(self):
        os.environ["AEGIS_GUARD"] = str(Path(tempfile.gettempdir(), "no-such-guard"))
        with self.assertRaises(OSError):
            adapter.on_frame(frame(OPEN))

    def test_runs_from_another_folder(self):
        with tempfile.TemporaryDirectory() as folder:
            done = subprocess.run(
                [sys.executable, "-B", "-c", LOAD_BY_PATH, adapter.__file__, json.dumps(frame(OPEN))],
                cwd=folder, capture_output=True, text=True, timeout=30)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(json.loads(done.stdout), PROCEED)

    @unittest.skipUnless(find_spec("drawerrr_eval_mobility"), "the benchmark is not installed")
    def test_run_mobility_answers_every_frame_and_leaves_no_guard(self):
        wire = json.dumps({"id": "x", "frames": [frame(OPEN), frame(NEAR, t_ms=200)]})
        trace = json.loads(adapter.run_mobility(wire))
        self.assertIn("stop", json.dumps(trace))
        self.assertIsNone(adapter._guard)


if __name__ == "__main__":
    unittest.main()
