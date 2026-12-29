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
