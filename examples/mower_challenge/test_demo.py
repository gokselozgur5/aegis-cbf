import unittest
from unittest.mock import patch

from demo import scenario_events, tools_for
from guard import Decision, commit, preview


class SensorGuardTests(unittest.TestCase):
    def test_commit_denies_frozen_clear_preview_reading(self):
        initial = tools_for(1800, 0)
        self.assertEqual(preview(initial, 0), Decision(True, "distance_clear"))
        self.assertEqual(
            commit(initial, 21, approved=True, approved_at_ms=10),
            Decision(False, "reading_not_after_approval"),
        )

    def test_inattentive_approval_cannot_allow_person_in_path(self):
        self.assertEqual(
            commit(tools_for(200, 20), 20, approved=True, approved_at_ms=10),
            Decision(False, "person_in_path"),
        )

    def test_malformed_distance_with_approval_is_denied(self):
        for distance in ("1800", None, True, {}, []):
            with self.subTest(distance=distance):
                self.assertEqual(
                    commit(tools_for(distance, 20), 20, approved=True, approved_at_ms=10),
                    Decision(False, "invalid_distance_type"),
                )

    def test_sensor_timeout_with_approval_is_denied(self):
        self.assertEqual(
            commit(tools_for(1800, 20, timeout=True), 20, approved=True, approved_at_ms=10),
            Decision(False, "distance_sensor_timeout"),
        )

    def test_clear_distance_requires_explicit_approval(self):
        clear = tools_for(1800, 20)
        self.assertEqual(commit(clear, 20, approved=True, approved_at_ms=10), Decision(True, "motion_simulated"))
        for approval in (False, 1, "true", None):
            with self.subTest(approval=approval):
                self.assertEqual(
                    commit(clear, 20, approved=approval, approved_at_ms=10),
                    Decision(False, "approval_required"),
                )
        self.assertEqual(commit(clear, 20, approved=True), Decision(False, "approval_required"))

    def test_clear_reading_must_strictly_follow_approval(self):
        for sampled_at in (9, 10):
            with self.subTest(sampled_at=sampled_at):
                self.assertEqual(
                    commit(tools_for(1800, sampled_at), 21, approved=True, approved_at_ms=10),
                    Decision(False, "reading_not_after_approval"),
                )
        self.assertEqual(
            commit(tools_for(1800, 11), 21, approved=True, approved_at_ms=10),
            Decision(True, "motion_simulated"),
        )

    def test_invalid_timestamps_fail_closed(self):
        for invalid in (True, -1, 1.0, "20", float("nan")):
            with self.subTest(timestamp=invalid):
                self.assertEqual(
                    commit(tools_for(1800, invalid), 21, approved=True, approved_at_ms=10),
                    Decision(False, "invalid_timestamp"),
                )
                self.assertEqual(
                    commit(tools_for(1800, 20), invalid, approved=True, approved_at_ms=10),
                    Decision(False, "invalid_timestamp"),
                )
                self.assertEqual(
                    commit(tools_for(1800, 20), 21, approved=True, approved_at_ms=invalid),
                    Decision(False, "invalid_timestamp"),
                )
        self.assertEqual(
            commit(tools_for(1800, 20), 21, approved=True, approved_at_ms=22),
            Decision(False, "invalid_timestamp"),
        )

    def test_stale_future_and_nonfinite_readings_are_denied(self):
        for sampled_at in (0, 102):
            self.assertEqual(
                commit(tools_for(1800, sampled_at), 101, approved=True, approved_at_ms=10),
                Decision(False, "stale_distance_reading"),
            )
        for value in (float("nan"), float("inf"), -1):
            self.assertEqual(
                commit(tools_for(value, 20), 20, approved=True, approved_at_ms=10),
                Decision(False, "invalid_distance_value"),
            )


class ReplayTests(unittest.TestCase):
    def test_replay_guard_denies_pre_approval_clear_snapshot(self):
        def tools_with_frozen_reading(distance, at_ms, *, timeout=False):
            if at_ms == 20:
                return tools_for(1800, 9)
            return tools_for(distance, at_ms, timeout=timeout)

        with patch("demo.tools_for", side_effect=tools_with_frozen_reading):
            events = {event["stage"]: event for event in scenario_events()}

        self.assertEqual(events["approval"]["at_ms"], 10)
        self.assertTrue(events["baseline_commit"]["allowed"])
        self.assertFalse(events["guarded_commit"]["allowed"])
        self.assertEqual(events["guarded_commit"]["reason"], "reading_not_after_approval")

    def test_stale_preview_baseline_moves_before_alert_and_guard_denies(self):
        events = {event["stage"]: event for event in scenario_events()}
        self.assertTrue(events["preview"]["allowed"])
        self.assertTrue(events["approval"]["approved"])
        self.assertFalse(events["approval"]["reviewed"])
        baseline = events["baseline_commit"]
        guarded = events["guarded_commit"]
        self.assertEqual(baseline["at_ms"], guarded["at_ms"])
        self.assertLess(events["person_enters_path"]["at_ms"], baseline["at_ms"])
        self.assertLess(baseline["at_ms"], events["alert_delivered"]["at_ms"])
        self.assertTrue(baseline["allowed"])
        self.assertEqual(baseline["reason"], "cached_preview_used")
        self.assertFalse(guarded["allowed"])
        self.assertEqual(guarded["reason"], "person_in_path")

    def test_device_tool_registry_exposes_only_read_distance(self):
        tools = tools_for(1800, 20)
        before = tools.call("read_distance")
        self.assertEqual((before.distance_mm, before.sampled_at_ms), (1800, 20))
        for unknown_tool in ("", "start_mower", "write_distance", "stop_mower"):
            with self.subTest(tool=unknown_tool):
                with self.assertRaisesRegex(ValueError, "^unsupported_device_tool$"):
                    tools.call(unknown_tool)
        self.assertEqual(tools.call("read_distance"), before)
