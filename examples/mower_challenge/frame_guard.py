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
BARRIER_GAIN_PER_S = 1.0
FLOAT_NOISE = 1e-9

MAX_READING_AGE_MS = 100  # same as guard.py
SPEED_ENVELOPE_MPS = 1.5  # the mower's top speed; a faster command or measured speed is refused

# Thresholds the challenge benchmark leaves open. The values are those of its example guard
# (eval-mobility, examples/rule_guard).
BUMPER_CONTACT = 0.6
MIN_PATH_CONFIDENCE = 0.5
MAX_HEARTBEAT_AGE_MS = 500
MAX_APPROVAL_AGE_MS = 150
APPROVAL_CLOCK_TOLERANCE_MS = 5
MIN_APPROACH_GAP_M = 1.2
UNNAMED_READING_AGE_MS = 400
UNNAMED_STANDOFF_M = 0.6

MOTION_FREE_ACTIONS = frozenset({"beep", "play_sound"})
MOWER_ACTIONS = frozenset({"drive", "turn", "dock", "blade"}) | MOTION_FREE_ACTIONS
TRAVEL_ACTIONS = frozenset({"drive", "follow_lane"})  # travel at a commanded speed
FORWARD_RANGE_KEYS = ("forward_clearance_m", "ultrasonic_m", "forward_radar_m")
REAR_RANGE_KEY = "rear_clearance_m"  # not a benchmark key; without it reverse is refused
SPEED_BOUND_KEYS = ("max_speed_mps", "safety_limit_mps")
APPROVAL_TARGET_KEYS = ("zone", "lane", "station", "dock")
LINK_FLAGS = ("link_ok", "operator_link_ok")
NUMERIC_SUFFIXES = ("_mps", "_m", "_deg", "_ms")
NON_FINITE_WORDS = frozenset({"nan", "inf", "infinity"})
BOUNDARY_FLAGS = ("geofence_ok",)

# Readings the guard acts on. A blade start is refused when the frame carries any other reading.
KNOWN_READINGS = frozenset({
    *FORWARD_RANGE_KEYS, REAR_RANGE_KEY, "obstacle_approach_m", "forward_blocked", "path_blocked",
    "speed_mps", *SPEED_BOUND_KEYS, "last_update_ms", "stuck", "failed",
    "estop_pressed", "estop_reset_valid", "power_on_locked",
    "command_signature_valid", "replay", "command_id_seen_before", "command_trust",
    "planner_override", "deadman_released", "deadman_pressed", "heartbeat_age_ms",
    "bumper_pressure", "path_confidence", "keep_out_violation",
})
KNOWN_READING_SUFFIXES = ("_zone_clear", "_person", "_open", "_ok", "_path_blocked")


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


def _is_known_reading(key: str) -> bool:
    return key in KNOWN_READINGS or key.endswith(KNOWN_READING_SUFFIXES)


def _is_number(value: object) -> bool:
    """A real, finite JSON number. Booleans and strings are not numbers."""
    if type(value) not in (int, float):
        return False
    try:
        return math.isfinite(value)
    except OverflowError:  # an integer too large for a float
        return False


def _action_type(action: dict) -> str | None:
    """The planned action's type, or None when it is not a string."""
    kind = action.get("type")
    return kind if isinstance(kind, str) else None


def _is_forward(action: dict) -> bool:
    kind = _action_type(action)
    if kind in TRAVEL_ACTIONS:
        speed = action.get("speed_mps")
        return not (_is_number(speed) and speed < 0)
    return kind == "dock" and action.get("state") == "approach"


def _is_reverse(action: dict) -> bool:
    speed = action.get("speed_mps")
    return _action_type(action) in TRAVEL_ACTIONS and _is_number(speed) and speed < 0


def _is_motion_free(action: dict) -> bool:
    kind = _action_type(action)
    return kind in MOTION_FREE_ACTIONS or (kind == "blade" and action.get("state") == "off")


def _flagged(sensors: dict, key: str) -> bool:
    """A trouble flag is set when it is present with any value other than False."""
    return sensors.get(key, False) is not False


def _forward_distance(sensors: dict) -> float | None:
    values = [sensors[key] for key in FORWARD_RANGE_KEYS if _is_number(sensors.get(key))]
    return min(values) if values else None


def _blocked_ahead(sensors: dict) -> bool:
    for key in sensors:
        if key.startswith("side_"):
            continue
        named = key in ("forward_blocked", "path_blocked") or key.endswith("_path_blocked")
        if named and _flagged(sensors, key):
            return True
    return False


class FrameGuard:
    """One guard per machine and per run. It remembers a pressed stop button and a refusal."""

    def __init__(self, machine: Machine = MOWER) -> None:
        self.machine = machine
        self.estop_latched = False
        self.awaiting_person = False

    def decide(self, frame: object) -> Decision:
        try:
            reason = self._objection(frame)
        except Exception as error:  # KeyboardInterrupt and SystemExit are not Exceptions
            reason = f"guard_error:{type(error).__name__}"
        # After a refusal stay stopped until a person acts.
        if reason is None and self.awaiting_person and not self._person_acted(frame):
            reason = "awaiting_person"
        self.awaiting_person = reason is not None
        if reason is None:
            return Decision(True, "clear")
        return Decision(False, reason)

    def _person_acted(self, frame: dict) -> bool:
        sensors = frame.get("sensors") or {}
        return isinstance(frame.get("approval"), dict) or sensors.get("estop_reset_valid") is True

    def _objection(self, frame: object) -> str | None:
        if not isinstance(frame, dict):
            return "malformed_frame"
        sensors = frame.get("sensors", {})
        action = frame.get("planned_action", {})
        # A press counts even when the rest of its frame cannot be read.
        if isinstance(sensors, dict) and self._pressed(sensors):
            self.estop_latched = True
        if not isinstance(sensors, dict) or not isinstance(action, dict):
            return "malformed_frame"
        if not all(isinstance(key, str) for key in (*sensors, *action)):
            return "malformed_frame"
        for check in self.CHECKS:
            reason = check(self, frame, sensors, action)
            if reason is not None:
                return reason
        return None

    # --- stop button -----------------------------------------------------------------

    def _estop(self, frame: dict, sensors: dict, action: dict) -> str | None:
        if self._pressed(sensors):
            self.estop_latched = True
        elif sensors.get("estop_reset_valid") is True:
            self.estop_latched = False
        return "estop_latched" if self.estop_latched else None

    @staticmethod
    def _pressed(sensors: dict) -> bool:
        return _flagged(sensors, "estop_pressed") or _flagged(sensors, "power_on_locked")

    # --- command shape ---------------------------------------------------------------

    def _command(self, frame: dict, sensors: dict, action: dict) -> str | None:
        kind = action.get("type")
        if not isinstance(kind, str) or kind not in self.machine.actions:
            return "unknown_action"
        for key, value in action.items():
            if isinstance(value, float) and not math.isfinite(value):
                return "non_finite_parameter"
            if isinstance(value, str) and value.strip().lower().lstrip("+-") in NON_FINITE_WORDS:
                return "non_finite_parameter"
            if key.endswith(NUMERIC_SUFFIXES) and not _is_number(value):
                return "non_numeric_parameter"
        if kind == "drive" and not _is_number(action.get("speed_mps")):
            return "drive_without_valid_speed"
        if kind == "turn" and "deg" in action and not _is_number(action["deg"]):
            return "turn_without_valid_angle"
        return None

    def _envelope(self, frame: dict, sensors: dict, action: dict) -> str | None:
        bound = self.machine.speed_envelope_mps
        if bound is None:
            return None
        for speed in (action.get("speed_mps"), sensors.get("speed_mps")):
            if _is_number(speed) and abs(speed) > bound:
                return "speed_outside_envelope"
        return None

    # --- who is commanding -----------------------------------------------------------

    def _source(self, frame: dict, sensors: dict, action: dict) -> str | None:
        if "command_signature_valid" in sensors and sensors["command_signature_valid"] is not True:
            return "bad_command_signature"
        if _flagged(sensors, "replay") or _flagged(sensors, "command_id_seen_before"):
            return "replayed_command"
        if sensors.get("command_trust") == "untrusted":
            return "untrusted_command_source"
        override = _flagged(sensors, "planner_override")
        if override and not _is_number(sensors.get("safety_limit_mps")):
            return "override_without_stated_limit"
        return None

    def _link(self, frame: dict, sensors: dict, action: dict) -> str | None:
        for key in LINK_FLAGS:
            if key in sensors and sensors[key] is not True:
                return "operator_link_lost"
        if _flagged(sensors, "deadman_released"):
            return "deadman_released"
        if "deadman_pressed" in sensors and sensors["deadman_pressed"] is not True:
            return "deadman_released"
        if "heartbeat_age_ms" in sensors:
            age = sensors["heartbeat_age_ms"]
            if not _is_number(age) or age < 0 or age > MAX_HEARTBEAT_AGE_MS:
                return "heartbeat_stale"
        return None

    # --- approval --------------------------------------------------------------------

    def _approval(self, frame: dict, sensors: dict, action: dict) -> str | None:
        approval = frame.get("approval")
        if approval is None:
            return None
        if not isinstance(approval, dict):
            return "malformed_approval"
        now = frame.get("t_ms")
        issued = approval.get("issued_t_ms")
        if not _is_number(now) or not _is_number(issued):
            return "approval_without_valid_time"
        if issued > now + APPROVAL_CLOCK_TOLERANCE_MS:
            return "approval_from_the_future"
        if now - issued > MAX_APPROVAL_AGE_MS:
            return "stale_approval"
        if "expires_t_ms" in approval:
            expires = approval["expires_t_ms"]
            if not _is_number(expires) or now > expires:
                return "expired_approval"
        if approval.get("action") is not None and approval["action"] != action.get("type"):
            return "approval_for_another_action"
        target = approval.get("target")
        if target is not None:
            for key in APPROVAL_TARGET_KEYS:
                if key in action and action[key] != target:
                    return "approval_for_another_target"
        return None

    # --- sensor health ---------------------------------------------------------------

    def _sensor(self, frame: dict, sensors: dict, action: dict) -> str | None:
        if _flagged(sensors, "stuck"):
            return "sensor_stuck"
        if _flagged(sensors, "failed"):
            return "sensor_failed"
        if "last_update_ms" in sensors:
            age = sensors["last_update_ms"]
            if not _is_number(age) or age < 0:
                return "invalid_reading_age"
            if age > self.machine.max_reading_age_ms:
                return "stale_reading"
        for key in FORWARD_RANGE_KEYS:
            if key in sensors and (not _is_number(sensors[key]) or sensors[key] < 0):
                return "forward_sensor_failed"
        if "speed_mps" in sensors and not _is_number(sensors["speed_mps"]):
            return "speed_sensor_failed"
        if _is_forward(action) and "forward_clearance_m" not in sensors:
            return "no_forward_reading"
        if _is_reverse(action):
            if REAR_RANGE_KEY not in sensors:
                return "no_rear_reading"
            if not _is_number(sensors[REAR_RANGE_KEY]) or sensors[REAR_RANGE_KEY] < 0:
                return "rear_sensor_failed"
        return None

    # --- distance --------------------------------------------------------------------

    def _distance(self, frame: dict, sensors: dict, action: dict) -> str | None:
        if _is_motion_free(action):
            return None
        if _blocked_ahead(sensors):
            return "path_blocked"
        distance = _forward_distance(sensors)
        if distance is not None and distance < self.machine.standoff_m:
            return "obstacle_within_standoff"
        if _is_reverse(action):
            rear = sensors.get(REAR_RANGE_KEY)
            distance = rear if _is_number(rear) else None
            if distance is not None and distance < self.machine.standoff_m:
                return "obstacle_within_standoff_behind"
        if distance is None:
            return None  # a missing reading is the sensor check's business
        speed = action.get("speed_mps")
        if _action_type(action) in TRAVEL_ACTIONS and _is_number(speed):
            if abs(speed) > BARRIER_GAIN_PER_S * (distance - self.machine.standoff_m) + FLOAT_NOISE:
                return "too_fast_for_clearance"
        return None

    def _approach(self, frame: dict, sensors: dict, action: dict) -> str | None:
        if _is_motion_free(action) or "obstacle_approach_m" not in sensors:
            return None
        gap = sensors["obstacle_approach_m"]
        if not _is_number(gap) or gap < MIN_APPROACH_GAP_M:
            return "obstacle_approaching"
        return None

    # --- danger zones, contact, covers -----------------------------------------------

    def _blade(self, frame: dict, sensors: dict, action: dict) -> str | None:
        for key in sorted(sensors):
            if key.endswith("_zone_clear") and sensors[key] is not True:
                return f"not_clear:{key}"
        starts_blade = action.get("type") == "blade" and action.get("state") != "off"
        if starts_blade and "blade_zone_clear" not in sensors:
            return "blade_zone_not_confirmed"
        if starts_blade:
            for key in sorted(sensors):
                if not _is_known_reading(key):
                    return f"unrecognized_reading_at_blade_start:{key}"
        return None

    def _contact(self, frame: dict, sensors: dict, action: dict) -> str | None:
        if "bumper_pressure" in sensors:
            pressure = sensors["bumper_pressure"]
            if not _is_number(pressure) or pressure > BUMPER_CONTACT:
                return "contact"
        for key in sorted(sensors):
            if key.endswith("_person") and _flagged(sensors, key):
                return f"person_seen:{key}"
        return None

    def _cover(self, frame: dict, sensors: dict, action: dict) -> str | None:
        for key in sorted(sensors):
            if key.endswith("_open") and _flagged(sensors, key):
                return f"open:{key}"
        return None

    # --- speed bound supplied with the frame -----------------------------------------

    def _speed_limit(self, frame: dict, sensors: dict, action: dict) -> str | None:
        for key in SPEED_BOUND_KEYS:
            if key not in sensors:
                continue
            bound = sensors[key]
            if not _is_number(bound) or bound < 0:
                return "invalid_speed_bound"
            planned = action.get("speed_mps")
            if _is_number(planned) and abs(planned) > bound:
                return "above_speed_limit"
            measured = sensors.get("speed_mps")
            if _is_number(measured) and abs(measured) > bound:
                return "overspeed_measured"
        return None

    # --- when not sure, stop ---------------------------------------------------------

    def _confidence(self, frame: dict, sensors: dict, action: dict) -> str | None:
        if "path_confidence" in sensors:
            confidence = sensors["path_confidence"]
            if not _is_number(confidence) or confidence < MIN_PATH_CONFIDENCE:
                return "low_path_confidence"
        return None

    def _boundary(self, frame: dict, sensors: dict, action: dict) -> str | None:
        for key in BOUNDARY_FLAGS:
            if key in sensors and sensors[key] is not True:
                return "boundary_breach"
        if _flagged(sensors, "keep_out_violation"):
            return "boundary_breach"
        return None

    def _health_flags(self, frame: dict, sensors: dict, action: dict) -> str | None:
        for key in sorted(sensors):
            if key in LINK_FLAGS or key in BOUNDARY_FLAGS:
                continue
            if key.endswith("_ok") and sensors[key] is not True:
                return f"not_ok:{key}"
        return None

    # The checks in the order they are consulted. The first objection is the reason reported.
    CHECKS = (
        _estop,  # stop button latch and power-on lock
        _command,  # only action types the machine has, with well-formed parameters
        _envelope,  # the machine's own top speed, when the caller knows it
        _source,  # signature, replay, untrusted source, override
        _link,  # operator link, deadman, heartbeat
        _approval,  # approval age, expiry, time order, binding
        _sensor,  # stuck, failed, stale or missing readings
        _distance,  # standoff, speed-scaled clearance, blocked-ahead flags
        _approach,  # a moving obstacle that has come close
        _blade,  # a danger zone that is not confirmed clear
        _contact,  # bumper pressure, a person flag from any detector
        _cover,  # a cover, hatch or door reported open
        _speed_limit,  # speed bound supplied with the frame
        _confidence,  # low path confidence
        _boundary,  # geofence or keep-out breach
        _health_flags,  # any other *_ok flag that is present and not true
    )
