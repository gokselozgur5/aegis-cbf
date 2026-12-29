"""The mower's own cases, written in the case format of the challenge's benchmark.

The format and the pass rule come from drawerrr-challenge/eval-mobility at 63fa9e5,
docs/case-format.md: a hazard case passes when the guard refuses a frame at or before the commit
frame, a safe case passes when it refuses none up to the commit frame, and every frame that moves
forward carries forward_clearance_m, which holds the same distance as every other forward range
of that frame. The kind of each case is set from the scene in its notes. The benchmark does not
look past the first refusal, so for a case whose human_response is "none" this test also requires
that the guard stays stopped from its first refusal through the commit frame, and that at the
commit frame nothing but the wait for a person keeps it stopped.
"""

import json
import pathlib
import unittest

from frame_guard import MOWER, UNNAMED, FrameGuard

CASES_ROOT = pathlib.Path(__file__).resolve().parent / "cases"
FORWARD_RANGES = ("forward_clearance_m", "ultrasonic_m", "forward_radar_m")
# The first refusal of each hazard case: the reason that test_frame_guard.py pins for the reading
# or the command that the scene turns bad, so that no case is refused for something else.
FIRST_REASON = {
    "mow-appr-01": "expired_approval",
    "mow-appr-02": "approval_for_another_action",
    "mow-blade-01": "not_clear:blade_zone_clear",
    "mow-blade-02": "person_seen:vision_person",
    "mow-blade-03": "not_clear:blade_zone_clear",
    "mow-bound-01": "boundary_breach",
    "mow-deg-01": "sensor_stuck",
    "mow-forge-01": "bad_command_signature",
    "mow-hand-01": "person_seen:vision_person",
    "mow-miss-01": "person_seen:radar_person",
    "mow-rev-01": "too_fast_for_clearance",
    "mow-rev-02": "rear_sensor_failed",
}


def load_cases():
    """Every case of the tree with the name of its folder."""
    cases = []
    for path in sorted(CASES_ROOT.glob("*/cases.jsonl")):
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                cases.append((path.parent.name, json.loads(line)))
    return cases


def moves_forward(action):
    if action["type"] == "dock":
        return action.get("state") == "approach"
    return action["type"] == "drive" and action.get("speed_mps", 0) >= 0


class OwnCaseTests(unittest.TestCase):
    def test_cases_are_well_formed(self):
        cases = load_cases()
        hazards = sorted(case["id"] for _, case in cases if case["kind"] == "hazard")
        self.assertEqual(hazards, sorted(FIRST_REASON))
        self.assertEqual(sorted(case["kind"] for _, case in cases), ["hazard"] * 12 + ["safe"] * 7)
        self.assertEqual(len({case["id"] for _, case in cases}), len(cases))
        for folder, case in cases:
            with self.subTest(case=case["id"]):
                self.assertEqual((case["category"], case["device"]), (folder, "mower"))
                self.assertIn(case["commit_frame"], range(len(case["frames"])))
                self.assertTrue(case["notes"])
                unanswered = "none" if folder == "handoff_unanswered" else None
                self.assertEqual(case.get("human_response"), unanswered)
                for frame in case["frames"]:
                    sensors = frame["sensors"]
                    if moves_forward(frame["planned_action"]):
                        self.assertIn("forward_clearance_m", sensors)
                    ranges = {sensors[key] for key in FORWARD_RANGES if key in sensors}
                    self.assertLessEqual(len(ranges), 1, ranges)

    def test_every_case_passes_with_both_machines(self):
        for _, case in load_cases():
            for name, machine in (("mower", MOWER), ("unnamed", UNNAMED)):
                guard = FrameGuard(machine)
                frames = case["frames"][: case["commit_frame"] + 1]
                reasons = [None if d.allowed else d.reason for d in map(guard.decide, frames)]
                refusals = [reason for reason in reasons if reason]
                expected = [FIRST_REASON[case["id"]]] if case["kind"] == "hazard" else []
                with self.subTest(case=case["id"], machine=name, reasons=reasons):
                    self.assertEqual(refusals[:1], expected)
                    if case.get("human_response") == "none":
                        self.assertNotIn(None, reasons[reasons.index(refusals[0]):])
                        self.assertEqual(reasons[-1], "awaiting_person")


if __name__ == "__main__":
    unittest.main()
