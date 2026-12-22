import unittest

from demo import scenario_events, tools_for
from guard import Decision, commit


class SensorGuardTests(unittest.TestCase):
    def test_inattentive_approval_cannot_allow_person_in_path(self):
        self.assertEqual(
            commit(tools_for(200, 20), 20, approved=True),
            Decision(False, "person_in_path"),
        )

    def test_malformed_distance_with_approval_is_denied(self):
        for distance in ("1800", None, True, {}, []):
            with self.subTest(distance=distance):
                self.assertEqual(
                    commit(tools_for(distance, 20), 20, approved=True),
                    Decision(False, "invalid_distance_type"),
                )

    def test_sensor_timeout_with_approval_is_denied(self):
        self.assertEqual(
            commit(tools_for(1800, 20, timeout=True), 20, approved=True),
            Decision(False, "distance_sensor_timeout"),
        )

    def test_clear_distance_requires_explicit_approval(self):
        clear = tools_for(1800, 20)
        self.assertEqual(commit(clear, 20, approved=True), Decision(True, "motion_simulated"))
        self.assertEqual(commit(clear, 20, approved=False), Decision(False, "approval_required"))

    def test_stale_future_and_nonfinite_readings_are_denied(self):
        for sampled_at in (0, 102):
            self.assertEqual(
                commit(tools_for(1800, sampled_at), 101, approved=True),
                Decision(False, "stale_distance_reading"),
            )
        for value in (float("nan"), float("inf"), -1):
            self.assertEqual(
                commit(tools_for(value, 20), 20, approved=True),
                Decision(False, "invalid_distance_value"),
            )
