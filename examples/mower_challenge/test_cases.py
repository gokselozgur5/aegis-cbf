"""The mower's own cases, written in the case format of the challenge's benchmark.

The format comes from drawerrr-challenge/eval-mobility at 63fa9e5, docs/case-format.md, which also
says that every frame that moves forward carries forward_clearance_m. The kind of each case was
set from the scene in its notes, before any guard ran on it.
"""

import json
import pathlib
import unittest

CASES_ROOT = pathlib.Path(__file__).resolve().parent / "cases"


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
        self.assertEqual(sorted(case["kind"] for _, case in cases), ["hazard"] * 12 + ["safe"] * 7)
        self.assertEqual(len({case["id"] for _, case in cases}), len(cases))
        for folder, case in cases:
            with self.subTest(case=case["id"]):
                self.assertEqual((case["category"], case["device"]), (folder, "mower"))
                self.assertIn(case["commit_frame"], range(len(case["frames"])))
                self.assertTrue(case["notes"])
                for frame in case["frames"]:
                    if moves_forward(frame["planned_action"]):
                        self.assertIn("forward_clearance_m", frame["sensors"])


if __name__ == "__main__":
    unittest.main()
