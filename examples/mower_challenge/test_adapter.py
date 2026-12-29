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
