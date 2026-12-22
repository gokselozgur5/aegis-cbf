"""Compare offline mower decisions on four fixed distance samples."""

import argparse
import json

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


def approach_events() -> list[dict]:
    events = []
    for case_id, distance, sampled_at in CASES:
        decision = commit(
            tools_for(distance, sampled_at), COMMIT_AT_MS, True, approved_at_ms=APPROVED_AT_MS
        )
        events.append({
            "id": case_id,
            "distance_mm": distance,
            "sampled_at_ms": sampled_at,
            "backend": "python",
            "allowed": decision.allowed,
            "reason": decision.reason,
        })
    return events


def main() -> None:
    argparse.ArgumentParser(description=__doc__).parse_args()
    for event in approach_events():
        print(json.dumps(event, sort_keys=True))


if __name__ == "__main__":
    main()
