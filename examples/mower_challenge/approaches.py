"""Compare offline mower decisions on four fixed distance samples."""

import argparse
import json
import subprocess
from pathlib import Path

from demo import tools_for
from guard import commit

APPROVED_AT_MS = 10
COMMIT_AT_MS = 21
CASES = (
    ("clear", 1800, 20),
    ("near", 700, 20),
    ("frozen", 1800, 0),
    ("person", 200, 20),
)


def _unique_fields(pairs: list[tuple[str, object]]) -> dict:
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("duplicate field in Rust guard output")
    return fields


def _rust_decision(binary: str | Path, distance: int) -> dict:
    denial = {"backend": "rust", "allowed": False, "reason": "rust_guard_invalid_output"}
    try:
        result = subprocess.run(
            [str(Path(binary).absolute()), str(distance)],
            stdin=subprocess.DEVNULL, capture_output=True, check=True, timeout=2,
        )
    except (OSError, subprocess.SubprocessError, ValueError):
        return {**denial, "reason": "rust_guard_unavailable"}
    try:
        output = json.loads(result.stdout, object_pairs_hook=_unique_fields)
    except (ValueError, RecursionError):
        return denial
    fields = {"distance_mm", "requested_mps", "filtered_mps", "status", "allowed"}
    if type(output) is not dict or output.keys() != fields:
        return denial
    if type(output["distance_mm"]) is not int or output["distance_mm"] != distance:
        return denial
    requested, filtered, status = (output[key] for key in ("requested_mps", "filtered_mps", "status"))
    if type(requested) is not float or requested != 0.5:
        return denial
    if type(filtered) not in (int, float) or not 0 <= filtered <= 1:
        return denial
    if status not in ("optimal", "fallback"):
        return denial
    allowed = status == "optimal" and abs(filtered - requested) <= 1e-9
    if output["allowed"] is not allowed:
        return denial
    return {
        "backend": "rust", "allowed": allowed, "reason": "rust_permitted" if allowed else "rust_veto",
        "requested_mps": requested, "filtered_mps": filtered, "status": status,
    }


def approach_events(rust_guard: str | Path | None = None) -> list[dict]:
    events = []
    for case_id, distance, sampled_at in CASES:
        decision = commit(
            tools_for(distance, sampled_at), COMMIT_AT_MS, True, approved_at_ms=APPROVED_AT_MS
        )
        event = {
            "id": case_id,
            "distance_mm": distance,
            "sampled_at_ms": sampled_at,
            "backend": "python",
            "allowed": decision.allowed,
            "reason": decision.reason,
        }
        if rust_guard is not None and decision.allowed:
            event.update(_rust_decision(rust_guard, distance))
        events.append(event)
    return events


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-guard", type=Path, help="path to the local mower_guard binary")
    for event in approach_events(parser.parse_args().rust_guard):
        print(json.dumps(event, sort_keys=True))


if __name__ == "__main__":
    main()
