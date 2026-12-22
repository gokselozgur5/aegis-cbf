import json
import subprocess
import sys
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

    def test_rust_process_errors_do_not_fall_back_to_python(self):
        for error in (
            FileNotFoundError(),
            subprocess.CalledProcessError(1, "mower_guard"),
            subprocess.TimeoutExpired("mower_guard", 2),
        ):
            with self.subTest(error=error), patch("approaches.subprocess.run", side_effect=error):
                self.assert_rust_denied(approach_events("mower_guard"), "rust_guard_unavailable")

    def test_rust_output_must_match_protocol_and_decision(self):
        conflicting = '{"allowed": false,' + json.dumps(solver_output(1800))[1:]
        bad_outputs = [b"\xff", b"not JSON", b"[]", b"{}", conflicting]
        for key, value in (
            ("distance_mm", 1800.0),
            ("distance_mm", 1801),
            ("requested_mps", 0.4),
            ("filtered_mps", float("inf")),
            ("filtered_mps", float("nan")),
            ("filtered_mps", True),
            ("filtered_mps", "0.5"),
            ("filtered_mps", 0.49),
            ("status", "fallback"),
            ("status", "other"),
            ("allowed", 1),
            ("allowed", False),
        ):
            bad_outputs.append(json.dumps({**solver_output(1800), key: value}))
        for output in bad_outputs:
            result = subprocess.CompletedProcess([], 0, stdout=output)
            with self.subTest(output=output), patch("approaches.subprocess.run", return_value=result):
                self.assert_rust_denied(approach_events("mower_guard"), "rust_guard_invalid_output")

    def assert_rust_denied(self, rows, reason):
        for row in rows[:2]:
            self.assertEqual((row["backend"], row["allowed"], row["reason"]), ("rust", False, reason))
            self.assertTrue({"requested_mps", "filtered_mps", "status"}.isdisjoint(row))


def verify_real_cli(binary: str) -> None:
    """Exercise the public Python CLI with a built Rust example."""
    cli = [sys.executable, "-B", str(Path(__file__).with_name("approaches.py"))]
    output = subprocess.check_output([*cli, "--rust-guard", binary], text=True, timeout=10)
    clear, near, frozen, person = map(json.loads, output.splitlines())
    check = unittest.TestCase()
    check.assertEqual((clear["id"], clear["backend"], clear["allowed"]), ("clear", "rust", True))
    check.assertEqual((near["id"], near["backend"], near["allowed"]), ("near", "rust", False))
    check.assertEqual((clear["reason"], near["reason"]), ("rust_permitted", "rust_veto"))
    check.assertEqual((clear["status"], near["status"]), ("optimal", "optimal"))
    check.assertAlmostEqual(clear["filtered_mps"], 0.5, delta=1e-9)
    check.assertAlmostEqual(near["filtered_mps"], 0.2, delta=1e-9)
    check.assertEqual([frozen, person], approach_events()[2:])
    print("Rust comparison CLI verified")


if __name__ == "__main__":
    verify_real_cli(sys.argv[1])
