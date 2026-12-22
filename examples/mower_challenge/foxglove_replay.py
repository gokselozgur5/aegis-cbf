"""Write the synthetic mower challenge as a local Foxglove MCAP file."""

import argparse
from itertools import groupby
from operator import itemgetter
from pathlib import Path

import foxglove
from foxglove.channels import FrameTransformChannel, SceneUpdateChannel
from foxglove.messages import (
    Color, CubePrimitive, FrameTransform, Pose, Quaternion, SceneEntity,
    SceneUpdate, SpherePrimitive, TextPrimitive, Timestamp, Vector3,
)

from approaches import approach_events
from demo import scenario_events

START_NS = 1_700_000_000_000_000_000
STEP_NS = 2_000_000_000
LANES = (("cached", "Cached preview", 1.25), ("guarded", "Commit-time guard", -1.25))
WHITE = Color(r=0.94, g=0.97, b=1.0, a=1.0)
STOP_RED = Color(r=1, g=0.35, b=0.32, a=1)
PERSON = Color(r=1, g=0.70, b=0.27, a=1)


def _pose(x: float, y: float, z: float) -> Pose:
    return Pose(position=Vector3(x=x, y=y, z=z), orientation=Quaternion(w=1.0))


def _lane(stamp: Timestamp, lane_id: str, label: str, y: float, seen: dict) -> SceneEntity:
    cached_moved = lane_id == "cached" and seen.get("baseline_commit", {}).get("allowed") is True
    guarded_stopped = lane_id == "guarded" and seen.get("guarded_commit", {}).get("allowed") is False
    mower_x = 0.30 if cached_moved else -1.65
    if cached_moved:
        label = f"{label} | MOVED"
    if guarded_stopped:
        label = f"{label} | STOP"
    cubes = [
        CubePrimitive(pose=_pose(0, y, -0.08), size=Vector3(x=5.0, y=1.7, z=0.14),
                      color=Color(r=0.14, g=0.23, b=0.3, a=1.0)),
        CubePrimitive(pose=_pose(mower_x, y, 0.24), size=Vector3(x=0.85, y=0.64, z=0.48),
                      color=Color(r=0.12, g=0.72, b=0.68, a=1.0)),
    ]
    spheres = []
    if "person_enters_path" in seen:
        cubes.append(CubePrimitive(
            pose=_pose(1.1, y, 0.58), size=Vector3(x=0.30, y=0.30, z=1.16), color=PERSON
        ))
        spheres.append(SpherePrimitive(
            pose=_pose(1.1, y, 1.32), size=Vector3(x=0.30, y=0.30, z=0.30), color=PERSON
        ))
    return SceneEntity(
        timestamp=stamp, frame_id="world", id=lane_id, cubes=cubes, spheres=spheres,
        texts=[TextPrimitive(pose=_pose(0, y + 0.65, 0.2), text=label,
                             billboard=True, font_size=0.25,
                             color=STOP_RED if guarded_stopped else WHITE)],
    )


def _scene(stamp: Timestamp, at_ms: int, seen: dict) -> SceneUpdate:
    alert = "Sensor alert delivered" if "alert_delivered" in seen else "Waiting for sensor alert"
    caption = SceneEntity(timestamp=stamp, frame_id="world", id="caption", texts=[
        TextPrimitive(pose=_pose(0, -2.6, 0.2), text=f"Audit {at_ms} ms | {alert}",
                      billboard=True, font_size=0.23, color=WHITE),
    ])
    return SceneUpdate(entities=[_lane(stamp, *lane, seen) for lane in LANES] + [caption])


def _solver_channel(context: foxglove.Context) -> foxglove.Channel:
    return foxglove.Channel("/mower/solver", context=context, schema={
        "title": "MowerSolverDecision",
        "type": "object",
        "properties": {
            "id": {"type": "string"}, "distance_mm": {"type": "integer"},
            "backend": {"type": "string"}, "allowed": {"type": "boolean"},
            "reason": {"type": "string"}, "status": {"type": "string"},
            "sampled_at_ms": {"type": "integer"}, "requested_mps": {"type": "number"},
            "filtered_mps": {"type": "number"},
        },
    })


def write_replay(path: Path, rust_guard: Path | None = None) -> None:
    context = foxglove.Context()
    audit = foxglove.Channel("/mower/audit", context=context)
    transforms = FrameTransformChannel("/mower/transforms", context=context)
    scene = SceneUpdateChannel("/mower/scene", context=context)
    solver_row = None
    if rust_guard is not None:
        solver_row = next(row for row in approach_events(rust_guard) if row["id"] == "near")
        solver = _solver_channel(context)
    seen = {}
    with foxglove.open_mcap(str(path), context=context):
        for index, (at_ms, events) in enumerate(groupby(scenario_events(), itemgetter("at_ms"))):
            log_time = START_NS + index * STEP_NS
            for event in events:
                seen[event["stage"]] = event
                audit.log(event, log_time=log_time)
            stamp = Timestamp(*divmod(log_time, 1_000_000_000))
            transforms.log(FrameTransform(timestamp=stamp, parent_frame_id="world",
                                          child_frame_id="replay_origin", rotation=Quaternion(w=1.0)),
                           log_time=log_time)
            scene.log(_scene(stamp, at_ms, seen), log_time=log_time)
        tail_time = log_time + STEP_NS
        tail_stamp = Timestamp(*divmod(tail_time, 1_000_000_000))
        scene.log(_scene(tail_stamp, at_ms, seen), log_time=tail_time)
        if solver_row is not None:
            solver.log(solver_row, log_time=tail_time)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new MCAP file path")
    parser.add_argument("--rust-guard", type=Path, help="optional local mower_guard binary")
    args = parser.parse_args()
    write_replay(args.output, args.rust_guard)


if __name__ == "__main__":
    main()
