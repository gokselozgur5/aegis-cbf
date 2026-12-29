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
