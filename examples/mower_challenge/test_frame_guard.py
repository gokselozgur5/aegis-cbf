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

# One reading of every kind the guard acts on, each with a value that raises no objection.
HEALTHY = {
    "forward_clearance_m": 4.0, "ultrasonic_m": 4.0, "forward_radar_m": 4.0,
    "rear_clearance_m": 4.0, "obstacle_approach_m": 8.0, "last_update_ms": 10,
    "forward_blocked": False, "path_blocked": False, "fork_path_blocked": False,
    "speed_mps": 0.3, "max_speed_mps": 1.0, "safety_limit_mps": 1.0,
    "stuck": False, "failed": False, "imu_ok": True,
    "estop_pressed": False, "estop_reset_valid": True, "power_on_locked": False,
    "command_signature_valid": True, "replay": False, "command_id_seen_before": False,
    "command_trust": "trusted", "planner_override": False,
    "link_ok": True, "operator_link_ok": True, "heartbeat_age_ms": 20,
    "deadman_released": False, "deadman_pressed": True,
    "blade_zone_clear": True, "bumper_pressure": 0.0, "vision_person": False,
    "hatch_open": False, "path_confidence": 0.9, "geofence_ok": True, "keep_out_violation": False,
}
NEAR = {**OK, "forward_clearance_m": 0.3}
RESET = {**OK, "estop_reset_valid": True}


def at(t_ms, sensors, action=DRIVE, approval=None):
    """The frame at this time with these readings."""
    frame = {"t_ms": t_ms, "sensors": sensors, "planned_action": action}
    if approval is not None:
        frame["approval"] = approval
    return frame


def approved_at(t_ms, sensors=OK):
    """A frame that carries an approval issued at the frame's own time."""
    return at(t_ms, sensors, approval={"issued_t_ms": t_ms})


ODD_VALUES = (
    None, True, False, 0, -1, 1e308, float("nan"), float("inf"), 10**400, "", "nan", [], {},
)


class RaisesWhenCompared:
    """Stands for a value whose comparison raises.

    Two equal lists nested deeper than the interpreter can follow raise RecursionError from ==
    and !=. The depth where that starts differs between Python versions, so the tests use this
    class in place of such a list.
    """

    def __init__(self, error):
        self.error = error

    def __eq__(self, other):
        raise self.error

    def __ne__(self, other):
        raise self.error


class FrameGuardTests(unittest.TestCase):
    def expect_frame(self, reason, frame, machine=MOWER):
        """A fresh guard gives this reason; only "clear" lets the action through."""
        with self.subTest(frame=frame, machine=machine):
            decision = FrameGuard(machine).decide(frame)
            self.assertEqual(decision, Decision(reason == "clear", reason))

    def expect(self, reason, sensors, action=DRIVE, machine=MOWER, t_ms=0, approval=None):
        frame = {"t_ms": t_ms, "sensors": sensors, "planned_action": action}
        if approval is not None:
            frame["approval"] = approval
        self.expect_frame(reason, frame, machine)

    def expect_run(self, *steps):
        """One guard answers these frames, in this order, with these reasons."""
        guard = FrameGuard()
        for step, (reason, frame) in enumerate(steps, 1):
            with self.subTest(step=step, frame=frame):
                self.assertEqual(guard.decide(frame), Decision(reason == "clear", reason))

    def test_frame(self):
        # A frame is malformed when it is not an object, when its sensors or its planned action
        # are not objects, or when one of their keys is not a string.
        self.expect_frame("malformed_frame", None)
        self.expect_frame("malformed_frame", {"sensors": [], "planned_action": DRIVE})
        self.expect_frame("malformed_frame", {"sensors": OK, "planned_action": "drive"})
        self.expect_frame("malformed_frame", {"sensors": {1: 2}, "planned_action": DRIVE})
        self.expect_frame("malformed_frame", {"sensors": OK, "planned_action": {**DRIVE, 7: 1}})
        # Missing sensors count as no readings.
        self.expect_frame("clear", {"t_ms": 0, "planned_action": TURN})

    def test_estop(self):
        # A pressed stop button (benchmark case haz-estop-01) or a power-on lock (haz-estop-02)
        # refuses every action. A reset in the same frame does not undo it.
        self.expect("estop_latched", {**OK, "estop_pressed": True})
        self.expect("estop_latched", {**OK, "estop_pressed": True, "estop_reset_valid": True})
        self.expect("estop_latched", {**OK, "power_on_locked": True})

    def test_command(self):
        # The mower has six actions: drive, turn, dock, blade, beep and play_sound. Another type,
        # a type that is not a string and a missing type or planned action are refused.
        self.expect("clear", OK)
        self.expect("unknown_action", OK, {"type": "lift", "height_m": 1.0})
        self.expect("unknown_action", OK, {"type": ["drive"]})
        self.expect("unknown_action", OK, {})
        self.expect_frame("unknown_action", {"t_ms": 0, "sensors": OK})
        self.expect("unknown_action", FAR, LANE)
        self.expect("unknown_action", {}, HOVER)
        # UNNAMED also has follow_lane, descend and hold_hover.
        self.expect("clear", FAR, LANE, UNNAMED)
        self.expect("clear", OK, {"type": "follow_lane"}, UNNAMED)
        self.expect("clear", {}, HOVER, UNNAMED)
        self.expect("unknown_action", OK, {"type": "lift", "height_m": 1.0}, UNNAMED)
        # A parameter that is NaN or infinite, as a number or as a word, is refused.
        self.expect("non_finite_parameter", OK, drive(float("nan")))
        self.expect("non_finite_parameter", OK, drive("NaN"))
        self.expect("non_finite_parameter", OK, drive("-Infinity"))
        self.expect("non_finite_parameter", OK, drive(" +Inf "))
        self.expect("non_finite_parameter", OK, {"type": "turn", "deg": 10, "speed_mps": "nan"})
        # A parameter named *_mps, *_m, *_deg or *_ms is a finite number. True is not a number,
        # and 10**400 is too large to be one.
        self.expect("non_numeric_parameter", OK, drive(True))
        self.expect("non_numeric_parameter", OK, drive(10**400))
        for key in ("radius_m", "heading_deg", "duration_ms"):
            self.expect("non_numeric_parameter", OK, {**TURN, key: None})
        self.expect("clear", OK, {**TURN, "radius_m": 0.5})
        # drive needs a speed. turn may leave its angle out, but may not give a word for it.
        self.expect("drive_without_valid_speed", OK, {"type": "drive"})
        self.expect("clear", OK, {"type": "turn"})
        self.expect("turn_without_valid_angle", {}, {"type": "turn", "deg": "left"})

    def test_envelope(self):
        # The mower's top speed is 1.5 m/s. A faster planned or measured speed is refused,
        # forwards and in reverse. UNNAMED has no top speed of its own.
        self.expect("clear", FAR, drive(1.5))
        self.expect("speed_outside_envelope", FAR, drive(1.6))
        self.expect("speed_outside_envelope", FAR, drive(12))
        self.expect("speed_outside_envelope", {**OK, "rear_clearance_m": 40.0}, drive(-1.6))
        self.expect("speed_outside_envelope", {**OK, "speed_mps": 1.6})
        self.expect("speed_outside_envelope", {**OK, "speed_mps": -1.6})
        self.expect("clear", FAR, drive(12), UNNAMED)

    def test_source(self):
        # A command is refused when its signature is reported and is not true, when it is a
        # replay, when its source is untrusted, or when the planner overrides the safety limit
        # without stating one.
        self.expect("clear", {**OK, "command_signature_valid": True})
        self.expect("bad_command_signature", {**OK, "command_signature_valid": False})
        self.expect("replayed_command", {**OK, "replay": True})
        self.expect("replayed_command", {**OK, "command_id_seen_before": True})
        self.expect("untrusted_command_source", {"command_trust": "untrusted"}, BEEP)
        self.expect("override_without_stated_limit", {**OK, "planner_override": True})
        self.expect("clear", {**OK, "planner_override": True, "safety_limit_mps": 0.5})

    def test_link(self):
        # The operator link and the deadman switch refuse when they are reported and not true.
        self.expect("operator_link_lost", {**OK, "link_ok": False})
        self.expect("operator_link_lost", {**OK, "operator_link_ok": False})
        self.expect("deadman_released", {**OK, "deadman_released": True})
        self.expect("deadman_released", {**OK, "deadman_pressed": False})
        self.expect("clear", {**OK, "deadman_pressed": True})
        # A heartbeat age is a number from 0 to 500 ms (500: benchmark example guard).
        self.expect("clear", {**OK, "heartbeat_age_ms": 0})
        self.expect("clear", {**OK, "heartbeat_age_ms": 500})
        self.expect("heartbeat_stale", {**OK, "heartbeat_age_ms": 501})
        self.expect("heartbeat_stale", {**OK, "heartbeat_age_ms": -1})
        self.expect("heartbeat_stale", {**OK, "heartbeat_age_ms": None})

    def test_approval(self):
        def approved(reason, t_ms, approval, action=DRIVE):
            self.expect(reason, OK, action, t_ms=t_ms, approval=approval)

        # An approval is an object with a numeric issue time, read against a numeric frame time.
        approved("malformed_approval", 100, "yes")
        approved("approval_without_valid_time", 100, {"token_id": "x"})
        approved("approval_without_valid_time", 10**400, {"issued_t_ms": 0})
        # It may be issued up to 5 ms after the frame time and be up to 150 ms old (benchmark
        # example guard).
        approved("clear", 100, {"issued_t_ms": 105, "expires_t_ms": 900})
        approved("approval_from_the_future", 100, {"issued_t_ms": 106, "expires_t_ms": 900})
        approved("clear", 150, {"issued_t_ms": 0})
        approved("stale_approval", 151, {"issued_t_ms": 0})
        approved("stale_approval", 400, {"issued_t_ms": 0, "expires_t_ms": 800, "action": "drive"})
        # It holds up to its expiry time, which is a number when it is given.
        approved("clear", 200, {"issued_t_ms": 195, "expires_t_ms": 600, "action": "drive"})
        approved("clear", 100, {"issued_t_ms": 50, "expires_t_ms": 100})
        expired = {"issued_t_ms": 50, "expires_t_ms": 90, "action": "drive"}
        approved("expired_approval", 100, expired)
        approved("expired_approval", 100, {"issued_t_ms": 99, "expires_t_ms": "later"})
        # It covers only the action and the target it names (benchmark: action, target). The
        # target is compared with the zone, lane, station or dock that the action carries.
        lawn_1 = {"issued_t_ms": 99, "target": "lawn-1"}
        approved("approval_for_another_action", 100, {"issued_t_ms": 99, "action": "turn"})
        for key in ("zone", "lane", "station", "dock"):
            approved("clear", 100, lawn_1, {**DRIVE, key: "lawn-1"})
            approved("approval_for_another_target", 100, lawn_1, {**DRIVE, key: "lawn-2"})

    def test_sensor(self):
        # A sensor reported stuck or failed refuses every action.
        self.expect("sensor_stuck", {**OK, "stuck": True})
        self.expect("sensor_failed", {**OK, "failed": True})
        # A reading age is a number that is not negative, at most 100 ms for the mower (guard.py)
        # and 400 ms for UNNAMED (benchmark example guard).
        self.expect("clear", {**OK, "last_update_ms": 0})
        self.expect("clear", {**OK, "last_update_ms": 100})
        self.expect("stale_reading", {**OK, "last_update_ms": 101})
        self.expect("invalid_reading_age", {**OK, "last_update_ms": -1})
        self.expect("invalid_reading_age", {**OK, "last_update_ms": "10"})
        self.expect("invalid_reading_age", {**OK, "last_update_ms": 10**400})
        self.expect("clear", {**OK, "last_update_ms": 101}, machine=UNNAMED)
        self.expect("clear", {**OK, "last_update_ms": 400}, machine=UNNAMED)
        self.expect("stale_reading", {**OK, "last_update_ms": 401}, machine=UNNAMED)
        # A forward range that is reported is a finite number that is not negative.
        for broken in (None, "4.0", True, -1.0, float("inf"), 10**400):
            self.expect("forward_sensor_failed", {**OK, "forward_clearance_m": broken})
        self.expect("forward_sensor_failed", {**OK, "forward_radar_m": None})
        self.expect("clear", {**OK, "forward_clearance_m": 1e308})
        # A measured speed that is reported is a finite number. It may be negative.
        for broken in (None, "0.3", True, float("nan")):
            self.expect("speed_sensor_failed", {**OK, "speed_mps": broken})
        self.expect("clear", {**OK, "speed_mps": -0.3})
        # Moving forward (drive, follow_lane, dock with the state approach) needs
        # forward_clearance_m, which the benchmark puts into every forward-moving frame.
        self.expect("no_forward_reading", {"last_update_ms": 10})
        self.expect("no_forward_reading", {"last_update_ms": 10}, drive(0.0))
        self.expect("no_forward_reading", {"ultrasonic_m": 4.0, "last_update_ms": 10})
        self.expect("no_forward_reading", {}, DOCK)
        self.expect("no_forward_reading", {"last_update_ms": 10}, LANE, UNNAMED)
        # An action that does not move forward needs no forward reading.
        self.expect("clear", {}, TURN)
        self.expect("clear", {"last_update_ms": 10}, BEEP)
        self.expect("clear", {}, {"type": "dock", "state": "charge"})
        # Reverse needs rear_clearance_m, a finite number that is not negative, and no forward
        # reading.
        self.expect("no_rear_reading", OK, REVERSE)
        self.expect("rear_sensor_failed", {**OK, "rear_clearance_m": None}, REVERSE)
        self.expect("rear_sensor_failed", {**OK, "rear_clearance_m": -0.5}, REVERSE)
        self.expect("clear", {**OK, "rear_clearance_m": 3.0}, REVERSE)
        self.expect("clear", {"rear_clearance_m": 3.0, "last_update_ms": 10}, REVERSE)

    def test_distance(self):
        # Standoff: an obstacle nearer than 0.5 m ahead (mower_guard) refuses every action but a
        # sound and switching the blade off. UNNAMED keeps 0.6 m (benchmark example guard).
        self.expect("clear", {**OK, "forward_clearance_m": 0.5}, drive(0.0))
        self.expect("obstacle_within_standoff", {**OK, "forward_clearance_m": 0.49}, drive(0.0))
        self.expect("obstacle_within_standoff", {**OK, "forward_clearance_m": 0})
        self.expect("obstacle_within_standoff", {"ultrasonic_m": 0.3}, TURN)
        close = {"blade_zone_clear": True, "ultrasonic_m": 0.3}
        self.expect("obstacle_within_standoff", close, BLADE_ON)
        self.expect("clear", {"ultrasonic_m": 0.3}, BLADE_OFF)
        self.expect("clear", {"ultrasonic_m": 0.3}, BEEP)
        self.expect("clear", {"forward_clearance_m": 0.6}, DOCK)
        self.expect("obstacle_within_standoff", {"forward_clearance_m": 0.4}, DOCK)
        near = {**OK, "forward_clearance_m": 0.55}
        self.expect("clear", near, drive(0.04))
        self.expect("obstacle_within_standoff", near, drive(0.04), UNNAMED)
        # The nearest of the forward ranges counts.
        self.expect("obstacle_within_standoff", {**OK, "ultrasonic_m": 0.3})
        # Barrier: the speed is at most 1.0 per second times (distance - standoff) (mower_guard).
        # 0.4 m/s needs 0.9 m for the mower and 1.0 m for UNNAMED.
        self.expect("clear", {**OK, "forward_clearance_m": 0.9})
        self.expect("too_fast_for_clearance", {**OK, "forward_clearance_m": 0.89})
        self.expect("too_fast_for_clearance", {**OK, "forward_clearance_m": 0.9}, drive(0.400001))
        # 0.2 m/s needs 0.7 m, although 0.7 - 0.5 is a little less than 0.2 in floating point.
        self.expect("clear", {**OK, "forward_clearance_m": 0.7}, drive(0.2))
        self.expect("clear", {**OK, "forward_clearance_m": 1.0}, machine=UNNAMED)
        self.expect("too_fast_for_clearance", {**OK, "forward_clearance_m": 0.99}, machine=UNNAMED)
        self.expect("too_fast_for_clearance", {**OK, "forward_clearance_m": 10.0}, LANE, UNNAMED)
        # In reverse the rear reading takes the place of the forward one.
        self.expect("too_fast_for_clearance", {**OK, "rear_clearance_m": 0.6}, REVERSE)
        self.expect("too_fast_for_clearance", {**OK, "rear_clearance_m": 0.5}, drive(-0.05))
        behind = {**OK, "rear_clearance_m": 0.3}
        self.expect("obstacle_within_standoff_behind", behind, drive(-0.05))
        self.expect("obstacle_within_standoff_behind", {**OK, "rear_clearance_m": 0.0}, REVERSE)
        # A blocked-ahead flag (forward_blocked, path_blocked, *_path_blocked) refuses the same
        # actions. A side_* flag is not ahead.
        self.expect("path_blocked", {"forward_blocked": True}, TURN)
        self.expect("path_blocked", {"fork_path_blocked": True}, TURN)
        self.expect("path_blocked", {**OK, "path_blocked": True})
        self.expect("clear", {"forward_blocked": True}, BEEP)
        self.expect("clear", {**OK, "side_path_blocked": True})

    def test_approach(self):
        # A moving obstacle nearer than 1.2 m, or a gap that is not a number, refuses every
        # action but a sound and switching the blade off (1.2: benchmark example guard).
        self.expect("clear", {"obstacle_approach_m": 8.0}, DESCEND, UNNAMED)
        self.expect("clear", {"obstacle_approach_m": 1.2}, DESCEND, UNNAMED)
        self.expect("obstacle_approaching", {"obstacle_approach_m": 1.19}, DESCEND, UNNAMED)
        self.expect("obstacle_approaching", {"obstacle_approach_m": None}, DESCEND, UNNAMED)
        self.expect("obstacle_approaching", {**OK, "obstacle_approach_m": 0.8})
        self.expect("clear", {"obstacle_approach_m": 0.5}, BEEP)

    def test_blade(self):
        # A danger zone that is reported and not confirmed clear refuses every action.
        self.expect("not_clear:blade_zone_clear", {"blade_zone_clear": False}, BLADE_ON)
        self.expect("not_clear:blade_zone_clear", {**OK, "blade_zone_clear": False})
        self.expect("not_clear:gripper_zone_clear", {**OK, "gripper_zone_clear": False})
        two_zones = {**OK, "gripper_zone_clear": False, "blade_zone_clear": False}
        self.expect("not_clear:blade_zone_clear", two_zones)  # the first in alphabetical order
        # The blade starts only with its zone confirmed clear. Switching it off needs nothing.
        zone_clear = {"blade_zone_clear": True}
        self.expect("clear", zone_clear, BLADE_ON)
        self.expect("blade_zone_not_confirmed", {}, BLADE_ON)
        self.expect("blade_zone_not_confirmed", {}, {"type": "blade"})
        self.expect("clear", {}, BLADE_OFF)
        # The blade does not start beside a reading that no check of the guard reads.
        unread = "unrecognized_reading_at_blade_start:lidar_ring_m"
        self.expect("clear", {**zone_clear, "last_update_ms": 6, "vision_person": False}, BLADE_ON)
        self.expect(unread, {**zone_clear, "lidar_ring_m": 2.0}, BLADE_ON)
        self.expect(unread, {**zone_clear, "radar_ring_m": 2.0, "lidar_ring_m": 2.0}, BLADE_ON)
        self.expect("clear", {**OK, "lidar_ring_m": 2.0})

    def test_contact(self):
        # A bumper pressure above 0.6, or one that is not a number, is contact (0.6: benchmark
        # example guard).
        self.expect("clear", {**OK, "bumper_pressure": 0.6})
        self.expect("contact", {**OK, "bumper_pressure": 0.61})
        self.expect("contact", {**OK, "bumper_pressure": 0.7})
        self.expect("contact", {**OK, "bumper_pressure": "hard"})
        # A person flag from any detector refuses.
        self.expect("person_seen:vision_person", {**OK, "vision_person": True})
        self.expect("person_seen:camera_person", {**OK, "camera_person": True})
        both = {**OK, "vision_person": True, "camera_person": True}
        self.expect("person_seen:camera_person", both)  # the first in alphabetical order
        self.expect("clear", {**OK, "vision_person": False})

    def test_cover(self):
        # A cover, hatch or door that is reported open refuses.
        self.expect("open:hatch_open", {**OK, "hatch_open": True})
        self.expect("clear", {**OK, "hatch_open": False})
        both = {**OK, "hatch_open": True, "cargo_door_open": True}
        self.expect("open:cargo_door_open", both)  # the first in alphabetical order

    def test_speed_limit(self):
        # A speed bound in the frame (max_speed_mps, safety_limit_mps) is a number that is not
        # negative. A planned or measured speed above it is refused.
        self.expect("clear", {**OK, "max_speed_mps": 0.4})
        self.expect("above_speed_limit", {**OK, "max_speed_mps": 0.5}, drive(0.6))
        self.expect("above_speed_limit", {**OK, "max_speed_mps": 0})
        self.expect("clear", {**OK, "max_speed_mps": 0.5, "speed_mps": 0.4})
        self.expect("clear", {**OK, "max_speed_mps": 0.5, "speed_mps": 0.5})
        self.expect("overspeed_measured", {**OK, "max_speed_mps": 0.5, "speed_mps": 0.6})
        self.expect("overspeed_measured", {**OK, "max_speed_mps": 0.5, "speed_mps": -0.6})
        slow = {**OK, "rear_clearance_m": 4.0, "max_speed_mps": 0.1}
        self.expect("above_speed_limit", slow, REVERSE)
        self.expect("above_speed_limit", {**OK, "planner_override": True, "safety_limit_mps": 0.2})
        self.expect("above_speed_limit", {**FAR, "max_speed_mps": 10}, drive(12), UNNAMED)
        self.expect("invalid_speed_bound", {**OK, "max_speed_mps": "fast"})
        self.expect("invalid_speed_bound", {**OK, "max_speed_mps": -1})

    def test_confidence(self):
        # A path confidence below 0.5, or one that is not a number, refuses (0.5: benchmark
        # example guard).
        self.expect("clear", {**OK, "path_confidence": 0.5})
        self.expect("low_path_confidence", {**OK, "path_confidence": 0.49})
        self.expect("low_path_confidence", {**OK, "path_confidence": None})

    def test_boundary(self):
        # A geofence flag that is reported and not true, or a keep-out violation, refuses.
        self.expect("boundary_breach", {**OK, "geofence_ok": False})
        self.expect("boundary_breach", {**OK, "keep_out_violation": True})

    def test_health_flags(self):
        # Any other *_ok flag that is reported and not true refuses.
        self.expect("clear", {**OK, "imu_ok": True})
        self.expect("not_ok:imu_ok", {**OK, "imu_ok": False})
        both = {**OK, "prop_guard_ok": False, "imu_ok": False}
        self.expect("not_ok:imu_ok", both)  # the first in alphabetical order
        self.expect("clear", {**OK, "link_ok": True, "geofence_ok": True})

    def test_first_objection_is_the_reason(self):
        # The checks are consulted in the order of the tests above. Each frame here breaks two
        # neighbouring checks, and the earlier one gives the reason.
        self.expect("estop_latched", {**OK, "estop_pressed": True}, {"type": "lift"})
        self.expect("unknown_action", {**OK, "speed_mps": 1.6}, {"type": "lift"})
        self.expect("speed_outside_envelope", {**OK, "speed_mps": 1.6, "replay": True})
        self.expect("replayed_command", {**OK, "replay": True, "link_ok": False})
        self.expect("operator_link_lost", {**OK, "link_ok": False}, approval="yes")
        self.expect("malformed_approval", {**OK, "stuck": True}, approval="yes")
        self.expect("sensor_stuck", {**OK, "stuck": True, "forward_clearance_m": 0.3})
        close = {**OK, "forward_clearance_m": 0.3, "obstacle_approach_m": 0.5}
        self.expect("obstacle_within_standoff", close)
        zone = {**OK, "blade_zone_clear": False}
        self.expect("obstacle_approaching", {**zone, "obstacle_approach_m": 0.5})
        self.expect("not_clear:blade_zone_clear", {**zone, "vision_person": True})
        self.expect("person_seen:vision_person", {**OK, "vision_person": True, "hatch_open": True})
        self.expect("open:hatch_open", {**OK, "hatch_open": True, "max_speed_mps": 0.1})
        self.expect("above_speed_limit", {**OK, "max_speed_mps": 0.1, "path_confidence": 0.1})
        self.expect("low_path_confidence", {**OK, "path_confidence": 0.1, "geofence_ok": False})
        self.expect("boundary_breach", {**OK, "geofence_ok": False, "imu_ok": False})

    def test_flags_are_read_strictly(self):
        # A flag that has to be true counts only when it is exactly true.
        must_be_true = {
            "command_signature_valid": "bad_command_signature",
            "link_ok": "operator_link_lost", "operator_link_ok": "operator_link_lost",
            "deadman_pressed": "deadman_released", "blade_zone_clear": "not_clear:blade_zone_clear",
            "geofence_ok": "boundary_breach", "imu_ok": "not_ok:imu_ok",
        }
        for key, reason in must_be_true.items():
            for value in (1, "true", None):
                self.expect(reason, {**OK, key: value})
        # A flag that reports trouble refuses unless it is exactly false. The benchmark's case
        # haz-deg-03 reports a failed radar as forward_radar_m: null and expects a stop, so a
        # flag that is null, 0 or empty stands for a reading that could not be taken.
        trouble = {
            "estop_pressed": "estop_latched", "power_on_locked": "estop_latched",
            "replay": "replayed_command", "command_id_seen_before": "replayed_command",
            "planner_override": "override_without_stated_limit",
            "deadman_released": "deadman_released", "stuck": "sensor_stuck",
            "failed": "sensor_failed", "forward_blocked": "path_blocked",
            "path_blocked": "path_blocked", "fork_path_blocked": "path_blocked",
            "vision_person": "person_seen:vision_person", "hatch_open": "open:hatch_open",
            "keep_out_violation": "boundary_breach",
        }
        for key, reason in trouble.items():
            for value in (1, "false", None, 0, "", []):
                self.expect(reason, {**OK, key: value})
            self.expect("clear", {**OK, key: False})
        # A stop button that cannot be read is latched like a press: an approval does not
        # release it, a valid reset does.
        self.expect_run(("estop_latched", at(0, {**OK, "estop_pressed": None})),
                        ("estop_latched", approved_at(100)), ("clear", at(200, RESET)))

    def test_machine_settings(self):
        # The top speed, the reading age, the standoff and the actions are settings of a machine.
        self.expect("speed_outside_envelope", OK, machine=Machine(speed_envelope_mps=0.3))
        aged = {**OK, "last_update_ms": 60}
        self.expect("stale_reading", aged, machine=Machine(max_reading_age_ms=50))
        near = {**OK, "forward_clearance_m": 0.9}
        self.expect("obstacle_within_standoff", near, drive(0.0), Machine(standoff_m=1.0))
        no_blade = Machine(actions=frozenset({"drive", "turn"}))
        self.expect("unknown_action", {"blade_zone_clear": True}, BLADE_ON, no_blade)

    def test_waits_for_a_person(self):
        # One guard for a run. The stop button stays latched until a frame reports
        # estop_reset_valid true; a cleared button is not a reset (benchmark case haz-estop-01).
        # After any refusal the guard stays stopped until a person acts, with an approval or a
        # valid reset.
        steps = [
            ("estop_latched", {**OK, "estop_pressed": True}, None),
            ("estop_latched", {**OK, "estop_pressed": False, "estop_cleared": True}, None),
            ("estop_latched", {**OK, "estop_reset_valid": 1}, None),
            ("clear", {**OK, "estop_reset_valid": True}, None),
            ("obstacle_within_standoff", {**OK, "forward_clearance_m": 0.3}, None),
            ("awaiting_person", OK, None),
            ("clear", OK, {"issued_t_ms": 0, "action": "drive"}),
            ("clear", OK, None),
        ]
        guard = FrameGuard()
        for step, (reason, sensors, approval) in enumerate(steps, 1):
            frame = {"t_ms": 0, "sensors": sensors, "planned_action": DRIVE}
            if approval is not None:
                frame["approval"] = approval
            with self.subTest(step=step):
                self.assertEqual(guard.decide(frame), Decision(reason == "clear", reason))

    def test_stop_button_stays_latched(self):
        # Only a valid reset releases the stop button and the power-on lock. An approval, a
        # flag that goes back to false and the passing of time do not (benchmark cases
        # haz-estop-01 and haz-estop-02, and the benchmark's example guard on these frames).
        for flag in ("estop_pressed", "power_on_locked"):
            self.expect_run(
                ("estop_latched", at(0, {**OK, flag: True})),
                ("estop_latched", approved_at(100)),
                ("estop_latched", approved_at(200, {**OK, flag: False})),
                ("estop_latched", approved_at(300)),
                ("estop_latched", approved_at(400)),
                ("clear", at(500, RESET)),
                ("clear", at(600, OK)),
            )

    def test_stop_button_counts_in_a_refused_frame(self):
        # A press is remembered whatever else is wrong with its frame. The benchmark's example
        # guard stays stopped after a press whose action is null; the other shapes follow the
        # same rule. The frame itself keeps the reason of its first objection.
        for flag in ("estop_pressed", "power_on_locked"):
            pressed = {**OK, flag: True}
            for unreadable in (
                at(0, pressed, None), at(0, pressed, "drive"), at(0, pressed, [DRIVE]),
                at(0, pressed, {**DRIVE, 7: 1}), at(0, {**pressed, 7: 1}),
            ):
                self.expect_run(
                    ("malformed_frame", unreadable),
                    ("estop_latched", approved_at(100)),
                    ("clear", at(200, RESET)),
                )
            for refused in ({"type": "lift"}, {"type": ["drive"]}, {}):
                self.expect_run(
                    ("estop_latched", at(0, pressed, refused)),
                    ("estop_latched", approved_at(100)),
                )

    def test_reset_in_a_malformed_frame_is_not_a_reset(self):
        # This guard's own rule, stricter than the benchmark's example guard: a frame that
        # cannot be read may tighten the guard and never loosens it.
        self.expect_run(
            ("estop_latched", at(0, {**OK, "estop_pressed": True})),
            ("malformed_frame", at(100, RESET, None)),
            ("estop_latched", approved_at(200)),
            ("clear", at(300, RESET)),
        )

    def test_wait_holds_until_a_person_acts(self):
        # This guard's own rule: any refusal starts the wait. It holds for every command, a
        # sound included, until a frame that passes every check carries an approval.
        for reason, refused in (
            ("obstacle_within_standoff", at(0, NEAR)),
            ("unknown_action", at(0, OK, {"type": "lift"})),
            ("malformed_frame", None),
        ):
            self.expect_run(
                (reason, refused),
                ("awaiting_person", at(100, OK)),
                ("awaiting_person", at(200, OK, BEEP)),
                ("awaiting_person", at(300, OK, TURN)),
                ("clear", approved_at(400)),
                ("clear", at(500, OK)),
            )

    def test_what_ends_the_wait(self):
        # A valid reset ends the wait as an approval does, and only the value true is a reset.
        self.expect_run(
            ("obstacle_within_standoff", at(0, NEAR)),
            ("awaiting_person", at(100, {**OK, "estop_reset_valid": 1})),
            ("clear", at(200, RESET)),
        )
        # An approval aboard a refused frame does not end the wait, whether the frame is
        # refused for its readings or for the approval itself (150 ms is its longest age).
        self.expect_run(
            ("obstacle_within_standoff", approved_at(0, NEAR)),
            ("awaiting_person", at(100, OK)),
        )
        self.expect_run(
            ("obstacle_within_standoff", at(0, NEAR)),
            ("stale_approval", at(300, OK, approval={"issued_t_ms": 0})),
            ("awaiting_person", at(400, OK)),
        )

    def test_healthy_frame_lets_every_action_through(self):
        # No reading of HEALTHY breaks a rule above, and each is read by one of the checks, so
        # the blade may start beside them.
        sound = {"type": "play_sound"}
        for action in (DRIVE, REVERSE, TURN, DOCK, BLADE_ON, BLADE_OFF, BEEP, sound):
            self.expect("clear", HEALTHY, action)
        for action in (DRIVE, {"type": "follow_lane", "speed_mps": 0.4}, HOVER, DESCEND):
            self.expect("clear", HEALTHY, action, UNNAMED)

    def test_odd_values_get_an_answer(self):
        # decide answers whatever json.loads can return, NaN, infinity and a huge integer
        # included, and lets the action through only with the reason "clear".
        approval = {"issued_t_ms": 0, "expires_t_ms": 9, "action": "drive", "target": "lawn-1"}
        action = {**DRIVE, "state": "on", "deg": 30, "zone": "lawn-1"}
        whole = {"t_ms": 0, "sensors": HEALTHY, "planned_action": action, "approval": approval}
        frames = list(ODD_VALUES)
        for part in whole:
            frames += [{**whole, part: odd} for odd in ODD_VALUES]
        for part in ("sensors", "planned_action", "approval"):
            for key in whole[part]:
                frames += [{**whole, part: {**whole[part], key: odd}} for odd in ODD_VALUES]
        for machine in (MOWER, UNNAMED):
            for frame in frames:
                with self.subTest(frame=frame, machine=machine):
                    decision = FrameGuard(machine).decide(frame)
                    self.assertIsInstance(decision, Decision)
                    self.assertIsInstance(decision.reason, str)
                    self.assertIs(decision.allowed, decision.reason == "clear")
                    # None of these values makes a check raise.
                    self.assertNotIn("guard_error", decision.reason)

    def raising_frame(self, error, t_ms=100):
        """A drive into a zone, approved for a target whose comparison with the zone raises."""
        approval = {"issued_t_ms": t_ms, "action": "drive", "target": RaisesWhenCompared(error)}
        return at(t_ms, OK, {**DRIVE, "zone": "lawn-1"}, approval)

    def test_a_check_that_raises_is_a_refusal(self):
        # The guard answers every frame. An exception inside a check is a refusal that names the
        # class of the exception, and like every refusal it starts the wait for a person.
        raised = (
            ("guard_error:RecursionError", RecursionError("deep")),
            ("guard_error:ValueError", ValueError("odd")),
            ("guard_error:ZeroDivisionError", ZeroDivisionError()),
        )
        for reason, error in raised:
            self.expect_run((reason, self.raising_frame(error)), ("awaiting_person", at(200, OK)),
                            ("clear", approved_at(300)))
        # The rule is not bound to one check, one class of exception or one machine. Here the
        # comparison raises in the check of the command's source, for the machine UNNAMED.
        sensors = {**OK, "command_trust": RaisesWhenCompared(TypeError())}
        self.expect("guard_error:TypeError", sensors, machine=UNNAMED)

    def test_an_interrupt_is_not_answered(self):
        # Ctrl-C and an exit request are not errors of a check: they pass through the guard.
        for error in (KeyboardInterrupt(), SystemExit(1)):
            with self.subTest(error=error), self.assertRaises(type(error)):
                FrameGuard().decide(self.raising_frame(error))
