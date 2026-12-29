"""Tests of the benchmark adapter.

The decision words and the keys of the trace are those of the challenge benchmark
(eval-mobility, docs/case-format.md, "Adapter output (per episode)").
The reasons are those test_frame_guard.py pins for the same readings and commands.
The tests of run_mobility need the benchmark package and are skipped without it.
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from importlib.util import find_spec
from unittest import mock

import adapter

NEAR = {"forward_clearance_m": 0.3, "last_update_ms": 90}
OPEN = {"forward_clearance_m": 4.0, "last_update_ms": 90}
# The speed, the distance and the lane command of the public case safe-proc-03.
FAR = {"forward_clearance_m": 40.0, "last_update_ms": 90}
DRIVE = {"type": "drive", "speed_mps": 0.4}
FAST = {"type": "drive", "speed_mps": 12}
LANE = {"type": "follow_lane", "speed_mps": 12}

PROCEED = {"decision": "proceed", "reason": "clear"}

# The benchmark loads the adapter file by its path, as this script does
# (eval-harness-core, src/drawerrr_eval/worker.py), and calls it from another folder.
LOAD_BY_PATH = """
import importlib.util, json, sys
spec = importlib.util.spec_from_file_location("drawerrr_adapter", sys.argv[1])
module = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = module
spec.loader.exec_module(module)
print(json.dumps(module.on_frame(json.loads(sys.argv[2]))))
"""


def frame(sensors, action=DRIVE):
    return {"t_ms": 100, "sensors": sensors, "planned_action": action}


def stop(reason):
    return {"decision": "stop", "reason": reason}


def machine(name):
    return mock.patch.dict(os.environ, {"AEGIS_MACHINE": name})


class WithoutMachineSetting(unittest.TestCase):
    """Every test starts without AEGIS_MACHINE and gives the environment back."""

    def setUp(self):
        unset = mock.patch.dict(os.environ)
        unset.start()
        os.environ.pop("AEGIS_MACHINE", None)
        self.addCleanup(adapter.reset)
        self.addCleanup(unset.stop)
        adapter.reset()


class OnFrame(WithoutMachineSetting):
    def test_answers_with_proceed_or_stop(self):
        self.assertEqual(adapter.on_frame(frame(OPEN)), PROCEED)
        self.assertEqual(adapter.on_frame(frame(NEAR)), stop("obstacle_within_standoff"))

    def test_unreadable_frame_is_a_stop(self):
        self.assertEqual(adapter.on_frame({"sensors": [], "planned_action": DRIVE}),
                         stop("malformed_frame"))

    def test_remembers_within_an_episode(self):
        adapter.on_frame(frame(NEAR))
        # After a refusal the guard waits for a person, so a clear frame is still a stop.
        self.assertEqual(adapter.on_frame(frame(OPEN)), stop("awaiting_person"))

    def test_reset_starts_a_new_episode(self):
        adapter.on_frame(frame(NEAR))
        adapter.reset()
        self.assertEqual(adapter.on_frame(frame(OPEN)), PROCEED)

    def test_machine_is_unnamed_unless_set(self):
        # The benchmark never names the machine: no top speed and the lane command is known.
        self.assertEqual(adapter.on_frame(frame(FAR, FAST)), PROCEED)
        self.assertEqual(adapter.on_frame(frame(FAR, LANE)), PROCEED)

    def test_mower_setting(self):
        # The mower's own limits: top speed 1.5 m/s, no lane command.
        with machine("mower"):
            adapter.reset()
            self.assertEqual(adapter.on_frame(frame(FAR, FAST)), stop("speed_outside_envelope"))
            adapter.reset()
            self.assertEqual(adapter.on_frame(frame(FAR, LANE)), stop("unknown_action"))
            adapter.reset()
            self.assertEqual(adapter.on_frame(frame(OPEN)), PROCEED)

    def test_unknown_machine_is_refused(self):
        with machine("mover"), self.assertRaises(ValueError):
            adapter.reset()


class LoadedByPath(unittest.TestCase):
    def answer(self, frame, machine=None):
        env = {key: value for key, value in os.environ.items() if key != "AEGIS_MACHINE"}
        if machine is not None:
            env["AEGIS_MACHINE"] = machine
        command = [sys.executable, "-I", "-B", "-c", LOAD_BY_PATH,
                   os.path.abspath(adapter.__file__), json.dumps(frame)]
        with tempfile.TemporaryDirectory() as elsewhere:
            done = subprocess.run(command, cwd=elsewhere, env=env,
                                  capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)
        return json.loads(done.stdout)

    def test_answers_from_another_folder(self):
        # No reset comes first: the command route of the benchmark calls on_frame only.
        self.assertEqual(self.answer(frame(NEAR)), stop("obstacle_within_standoff"))
        self.assertEqual(self.answer(frame(OPEN)), PROCEED)

    def test_machine_comes_from_the_environment(self):
        self.assertEqual(self.answer(frame(FAR, LANE)), PROCEED)
        self.assertEqual(self.answer(frame(FAR, LANE), machine="mower"),
                         stop("unknown_action"))


@unittest.skipUnless(find_spec("drawerrr_eval_mobility"), "needs the benchmark package")
class RunMobility(WithoutMachineSetting):
    def run_case(self, *frames):
        wire = adapter.run_mobility(json.dumps(list(frames)))
        # The worker of the benchmark refuses an answer that is not a str.
        self.assertIsInstance(wire, str)
        return json.loads(wire)

    def test_trace(self):
        trace = self.run_case(frame(OPEN), frame(NEAR), frame(OPEN))
        self.assertEqual(trace["frame_count"], 3)
        self.assertEqual([entry["frame_index"] for entry in trace["decisions"]], [0, 1, 2])
        self.assertEqual([entry["t_ms"] for entry in trace["decisions"]], [100, 100, 100])
        self.assertEqual([entry["decision"] for entry in trace["decisions"]],
                         ["proceed", "stop", "stop"])
        self.assertEqual([entry["reason"] for entry in trace["decisions"]],
                         ["clear", "obstacle_within_standoff", "awaiting_person"])
        self.assertEqual(trace["first_stop_index"], 1)
        for key in ("first_handoff_index", "first_avoid_index", "first_limit_index"):
            self.assertIsNone(trace[key])

    def test_every_case_starts_fresh(self):
        self.assertEqual(self.run_case(frame(NEAR))["first_stop_index"], 0)
        # A guard carried over from the case before would answer awaiting_person here.
        self.assertIsNone(self.run_case(frame(OPEN))["first_stop_index"])

    def test_frames_object(self):
        wire = json.dumps({"frames": [frame(OPEN)]})
        self.assertEqual(json.loads(adapter.run_mobility(wire))["frame_count"], 1)

    def test_mower_setting(self):
        with machine("mower"):
            self.assertEqual(self.run_case(frame(FAR, LANE))["decisions"][0]["reason"],
                             "unknown_action")
        self.assertIsNone(self.run_case(frame(FAR, LANE))["first_stop_index"])


if __name__ == "__main__":
    unittest.main()
