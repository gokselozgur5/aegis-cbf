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


@dataclass(frozen=True)
class Machine:
    """What the caller knows about the machine the guard sits on."""

    actions: frozenset = MOWER_ACTIONS
    speed_envelope_mps: float | None = SPEED_ENVELOPE_MPS  # None: no bound of the guard's own
    max_reading_age_ms: float = MAX_READING_AGE_MS
    standoff_m: float = STANDOFF_M


MOWER = Machine()
# For a caller that cannot name its machine, such as a benchmark that mixes devices: also accept
# lane following and the two flight commands, take speed bounds only from the frame, and use the
# reading age and standoff of the benchmark's example guard.
UNNAMED = Machine(
    actions=MOWER_ACTIONS | {"follow_lane", "descend", "hold_hover"},
    speed_envelope_mps=None,
    max_reading_age_ms=UNNAMED_READING_AGE_MS,
    standoff_m=UNNAMED_STANDOFF_M,
)


def _is_number(value: object) -> bool:
    """A real, finite JSON number. Booleans and strings are not numbers."""
    if type(value) not in (int, float):
        return False
    try:
        return math.isfinite(value)
    except OverflowError:  # an integer too large for a float
        return False
