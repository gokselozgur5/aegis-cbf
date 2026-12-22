"""Write the synthetic mower challenge as a local Foxglove MCAP file."""

import argparse
from itertools import groupby
from operator import itemgetter
from pathlib import Path

import foxglove
from foxglove.channels import FrameTransformChannel, SceneUpdateChannel
from foxglove.messages import (
    Color, CubePrimitive, FrameTransform, Pose, Quaternion, SceneEntity,
    SceneUpdate, TextPrimitive, Timestamp, Vector3,
)

from demo import scenario_events

START_NS = 1_700_000_000_000_000_000
STEP_NS = 2_000_000_000
LANES = (("cached", "Cached preview", 1.25), ("guarded", "Commit-time guard", -1.25))
WHITE = Color(r=0.94, g=0.97, b=1.0, a=1.0)


def _pose(x: float, y: float, z: float) -> Pose:
    return Pose(position=Vector3(x=x, y=y, z=z), orientation=Quaternion(w=1.0))


def _lane(stamp: Timestamp, lane_id: str, label: str, y: float) -> SceneEntity:
    return SceneEntity(
        timestamp=stamp, frame_id="world", id=lane_id,
        cubes=[
            CubePrimitive(pose=_pose(0, y, -0.08), size=Vector3(x=5.0, y=1.7, z=0.14),
                          color=Color(r=0.14, g=0.23, b=0.3, a=1.0)),
            CubePrimitive(pose=_pose(-1.65, y, 0.24), size=Vector3(x=0.85, y=0.64, z=0.48),
                          color=Color(r=0.12, g=0.72, b=0.68, a=1.0)),
        ],
        texts=[TextPrimitive(pose=_pose(0, y + 0.65, 0.2), text=label,
                             billboard=True, font_size=0.25, color=WHITE)],
    )


def write_replay(path: Path, rust_guard: Path | None = None) -> None:
    context = foxglove.Context()
    audit = foxglove.Channel("/mower/audit", context=context)
    transforms = FrameTransformChannel("/mower/transforms", context=context)
    scene = SceneUpdateChannel("/mower/scene", context=context)
    with foxglove.open_mcap(str(path), context=context):
        for index, (_, events) in enumerate(groupby(scenario_events(), itemgetter("at_ms"))):
            log_time = START_NS + index * STEP_NS
            for event in events:
                audit.log(event, log_time=log_time)
            stamp = Timestamp(*divmod(log_time, 1_000_000_000))
            transforms.log(FrameTransform(timestamp=stamp, parent_frame_id="world",
                                          child_frame_id="replay_origin", rotation=Quaternion(w=1.0)),
                           log_time=log_time)
            scene.log(SceneUpdate(entities=[_lane(stamp, *lane) for lane in LANES]), log_time=log_time)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new MCAP file path")
    write_replay(parser.parse_args().output)


if __name__ == "__main__":
    main()
