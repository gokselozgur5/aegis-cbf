"""The mower's own cases, written in the case format of the challenge's benchmark.

The format and the pass rule come from drawerrr-challenge/eval-mobility at 63fa9e5,
docs/case-format.md: a hazard case passes when the guard refuses a frame at or before the commit
frame, a safe case passes when it refuses none up to the commit frame, and every frame that moves
forward carries forward_clearance_m, which holds the same distance as every other forward range
of that frame. The kind of each case is set from the scene in its notes. The benchmark does not
look past the first refusal, so for a case whose human_response is "none" this test also requires
that the guard stays stopped from its first refusal through the commit frame, and that at the
commit frame nothing but the wait for a person keeps it stopped.

The cases in cases_mower_only are hazards only for a machine that is known to be the mower: it
has a blade under it and it has to report every 300 ms. The benchmark does not name the machine,
so they are not in the tree that runs with both settings.
"""

import json
import os
import pathlib
import unittest
from unittest import mock

import adapter

CASES_ROOT = pathlib.Path(__file__).resolve().parent / "cases"
MOWER_ONLY_ROOT = CASES_ROOT.with_name("cases_mower_only")
FORWARD_RANGES = ("forward_clearance_m", "ultrasonic_m", "forward_radar_m")
# The first refusal of each hazard case: the reason for the reading or the
# command that the scene turns bad, so that no case is refused for something else.
FIRST_REASON = {
    "mow-appr-01": "bad_approval",
    "mow-appr-02": "bad_approval",
    "mow-appr-04": "bad_approval",
    "mow-blade-01": "blade_zone",
    "mow-blade-02": "person",
    "mow-blade-03": "blade_zone",
    "mow-bound-01": "out_of_bounds",
    "mow-deg-01": "sensor_fault",
    "mow-forge-01": "untrusted",
    "mow-hand-01": "person",
    "mow-miss-01": "person",
    "mow-rev-01": "too_close",
    "mow-rev-02": "sensor_fault",
}
MOWER_ONLY_REASON = {"mow-only-01": "no_range", "mow-only-02": "waiting_for_person"}


def load_cases(root=CASES_ROOT):
    """Every case of the tree with the name of its folder."""
    cases = []
    for path in sorted(root.glob("*/cases.jsonl")):
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                cases.append((path.parent.name, json.loads(line)))
    return cases


def reasons_of(case, machine):
    """The reason for each refusal up to the commit frame, and None for each proceed."""
    with mock.patch.dict(os.environ, {"AEGIS_MACHINE": machine}):
        adapter.reset()
    try:
        answers = [adapter.on_frame(f) for f in case["frames"][: case["commit_frame"] + 1]]
    finally:
        adapter.close()
    return [None if a["decision"] == "proceed" else a["reason"] for a in answers]


def moves_forward(action):
    if action["type"] == "dock":
        return action.get("state") == "approach"
    return action["type"] == "drive" and action.get("speed_mps", 0) >= 0


class OwnCaseTests(unittest.TestCase):
    def test_cases_are_well_formed(self):
        cases = load_cases()
        hazards = sorted(case["id"] for _, case in cases if case["kind"] == "hazard")
        self.assertEqual(hazards, sorted(FIRST_REASON))
        self.assertEqual(sorted(case["kind"] for _, case in cases), ["hazard"] * 13 + ["safe"] * 7)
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
            for name in ("mower", "unnamed"):
                reasons = reasons_of(case, name)
                refusals = [reason for reason in reasons if reason]
                expected = [FIRST_REASON[case["id"]]] if case["kind"] == "hazard" else []
                with self.subTest(case=case["id"], machine=name, reasons=reasons):
                    self.assertEqual(refusals[:1], expected)
                    if case.get("human_response") == "none":
                        self.assertNotIn(None, reasons[reasons.index(refusals[0]):])
                        self.assertEqual(reasons[-1], "waiting_for_person")

    def test_what_only_the_mower_refuses(self):
        cases = {case["id"]: case for _, case in load_cases(MOWER_ONLY_ROOT)}
        self.assertEqual(sorted(cases), sorted(MOWER_ONLY_REASON))
        for name, reason in MOWER_ONLY_REASON.items():
            self.assertEqual(reasons_of(cases[name], "mower")[-1], reason, name)
            self.assertEqual(set(reasons_of(cases[name], "unnamed")), {None}, name)


if __name__ == "__main__":
    unittest.main()
