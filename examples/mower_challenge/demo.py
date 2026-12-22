"""Run the offline mower challenge and emit JSON Lines audit events."""

import json
from dataclasses import asdict

from device import DeviceApp, DistanceReading, ReadOnlyTools
from guard import cached_preview_baseline, commit, preview


def tools_for(distance: object, at_ms: int, *, timeout: bool = False) -> ReadOnlyTools:
    return ReadOnlyTools(DeviceApp(DistanceReading(distance, at_ms), timeout))


def scenario_events() -> list[dict]:
    initial = tools_for(1800, 0)
    cached = preview(initial, 0)
    approved = True
    approved_at_ms = 10
    person_in_path = tools_for(200, 20)
    return [
        {"stage": "preview", "at_ms": 0, **asdict(cached)},
        {"stage": "approval", "at_ms": approved_at_ms, "approved": approved, "reviewed": False},
        {"stage": "person_enters_path", "at_ms": 20},
        {"stage": "baseline_commit", "at_ms": 21, **asdict(cached_preview_baseline(cached, approved))},
        {
            "stage": "guarded_commit",
            "at_ms": 21,
            **asdict(commit(person_in_path, 21, approved, approved_at_ms=approved_at_ms)),
        },
        {"stage": "alert_delivered", "at_ms": 30},
        {
            "stage": "malformed_input",
            "at_ms": 31,
            **asdict(commit(tools_for("1800", 31), 31, approved, approved_at_ms=approved_at_ms)),
        },
        {
            "stage": "sensor_timeout",
            "at_ms": 32,
            **asdict(commit(tools_for(1800, 32, timeout=True), 32, approved, approved_at_ms=approved_at_ms)),
        },
    ]


if __name__ == "__main__":
    for event in scenario_events():
        print(json.dumps(event, sort_keys=True))
