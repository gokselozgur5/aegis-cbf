"""Tests of the frame guard: every planned action is let through or refused, with a reason.

The expected reason of every row was worked out by hand from the rule in the comment above it.
None was copied from the guard's output. The numbers in the rules come from:

- benchmark: the challenge's public benchmark, drawerrr-challenge/eval-mobility at 63fa9e5. Its
  docs/case-format.md describes the frames, and its example guard examples/rule_guard/adapter.py
  supplies the thresholds that document leaves open.
- mower_guard: crates/aegis-cli/examples/mower_guard.rs, the barrier h = d - 0.5 with gain 1.0.
- guard.py: MAX_READING_AGE_MS = 100.
- The mower's top speed of 1.5 m/s and the reading rear_clearance_m are this guard's own.
"""

import unittest

from frame_guard import MOWER, UNNAMED, FrameGuard, Machine
from guard import Decision


def drive(speed_mps):
    return {"type": "drive", "speed_mps": speed_mps}


OK = {"forward_clearance_m": 4.0, "last_update_ms": 10}
FAR = {"forward_clearance_m": 40.0, "last_update_ms": 10}
DRIVE = drive(0.4)
REVERSE = drive(-0.2)
TURN = {"type": "turn", "deg": 30}
DOCK = {"type": "dock", "state": "approach"}
BEEP = {"type": "beep"}
BLADE_ON = {"type": "blade", "state": "on"}
BLADE_OFF = {"type": "blade", "state": "off"}
LANE = {"type": "follow_lane", "speed_mps": 12}
HOVER = {"type": "hold_hover"}
DESCEND = {"type": "descend"}
