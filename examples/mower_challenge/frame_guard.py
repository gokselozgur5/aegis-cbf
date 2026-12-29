"""Frame guard for a robot mower: the last check before a planned action is carried out.

One call per control cycle: FrameGuard.decide(frame) -> Decision(allowed, reason).
A frame holds the time, the readings, the planned action and, when a person gave one, an approval:
{"t_ms": ..., "sensors": {...}, "planned_action": {"type": ...}, "approval": {...}}.
The guard never rewrites a command. It lets the planned action through or refuses it.
A refusal means: wheels stopped, blade off, a person has to act.

Standard library only. Python 3.10 or later.
"""

import math
from dataclasses import dataclass

from guard import Decision

# Distance barrier, same numbers as the Rust mower_guard example (h = d - 0.5, gain 1.0).
STANDOFF_M = 0.5

MAX_READING_AGE_MS = 100  # same as guard.py
SPEED_ENVELOPE_MPS = 1.5  # the mower's top speed; a faster command or measured speed is refused

# Thresholds the challenge benchmark leaves open. The values are those of its example guard
# (eval-mobility, examples/rule_guard).
UNNAMED_READING_AGE_MS = 400
UNNAMED_STANDOFF_M = 0.6

MOTION_FREE_ACTIONS = frozenset({"beep", "play_sound"})
MOWER_ACTIONS = frozenset({"drive", "turn", "dock", "blade"}) | MOTION_FREE_ACTIONS
