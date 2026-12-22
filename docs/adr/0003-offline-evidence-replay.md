# 0003 · Offline evidence replay

Status: Accepted

## Context

The mower example needs to show the ordering of preview, approval, simulated motion, guarded denial, and the later alert. The audit uses millisecond timestamps, which need slower playback for inspection.

## Decision

Generate one synthetic audit event sequence and consume it in the command-line, browser, and MCAP replays. Keep the original `at_ms` on each audit record. The MCAP exporter groups equal audit timestamps at the same playback instant and adds two playback seconds between distinct timestamps.

Record the original events on `/mower/audit` and derive the scene and transforms for Foxglove. With the optional Rust executable, attach the independent near-distance solver result on `/mower/solver` after the audit timeline. The browser reads local evidence routes. MCAP is a local recording for inspection and has no connection to mower hardware.

## Consequences

A viewer can inspect original event ordering and reasons alongside the rendered comparison. Playback spacing and illustrative positions are presentation data. The optional solver record describes a separate approach case and carries its own distance, sample time, and backend.

## Design comparison

A live telemetry stream could support a changing scenario but would require a running producer and expose the replay to delivery timing. A scene-only recording would be easier to render but would lose the original audit records. The local file keeps those records inspectable and the example repeatable, at the cost of a fixed scenario per recording.

## Implementation and verification

- [Synthetic audit sequence](../../examples/mower_challenge/demo.py#L14), [browser replay server](../../examples/mower_challenge/serve.py), and [replay HTTP tests](../../examples/mower_challenge/test_web.py).
- [MCAP writer](../../examples/mower_challenge/foxglove_replay.py#L83) and [decoded audit, scene, and solver tests](../../examples/mower_challenge/test_foxglove_replay.py).
