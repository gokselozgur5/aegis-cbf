import json
import subprocess
import unittest
from pathlib import Path
from unittest.mock import patch

from approaches import approach_events


def solver_output(distance, filtered=0.5, status="optimal", allowed=True):
    return {
        "distance_mm": distance, "requested_mps": 0.5, "filtered_mps": filtered,
        "status": status, "allowed": allowed,
    }


class ApproachTests(unittest.TestCase):
    def test_python_comparison_uses_guard_without_running_subprocess(self):
        with patch("approaches.subprocess.run") as run:
            rows = approach_events()

        run.assert_not_called()
        self.assertEqual(
            [(r["id"], r["distance_mm"], r["sampled_at_ms"], r["allowed"], r["reason"]) for r in rows],
            [
                ("clear", 1800, 20, True, "motion_simulated"),
                ("near", 700, 20, True, "motion_simulated"),
                ("frozen", 1800, 0, False, "reading_not_after_approval"),
                ("person", 200, 20, False, "person_in_path"),
            ],
        )
        self.assertTrue(all(r["backend"] == "python" and "status" not in r for r in rows))

    def test_rust_checks_only_python_approved_distances(self):
        with patch("approaches.subprocess.run") as run:
            run.side_effect = [
                subprocess.CompletedProcess([], 0, stdout=json.dumps(solver_output(1800))),
                subprocess.CompletedProcess([], 0, stdout=json.dumps(solver_output(700, 0.2, allowed=False))),
            ]
            clear, near, frozen, person = approach_events("local/mower_guard")

        attempted = [args[0] for args, _ in run.call_args_list]
        binary = str(Path("local/mower_guard").absolute())
        self.assertEqual(attempted, [[binary, "1800"], [binary, "700"]])
        self.assertEqual((clear["allowed"], clear["backend"], clear["filtered_mps"]), (True, "rust", 0.5))
        self.assertEqual((near["allowed"], near["reason"], near["filtered_mps"]), (False, "rust_veto", 0.2))
        self.assertEqual([frozen, person], approach_events()[2:])
