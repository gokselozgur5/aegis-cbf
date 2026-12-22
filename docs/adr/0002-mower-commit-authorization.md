# 0002 · Mower commit authorization

Status: Accepted

## Context

A clear preview can precede a change in the simulated mower's path. In the replay, a person enters at 20 ms, the command reaches its commit decision at 21 ms, and the sensor alert arrives at 30 ms.

## Decision

The Python guard owns authorization of a simulated motion attempt. It requires explicit operator approval, then reads distance again at commit time. Permission requires a valid reading in the configured age window, at or beyond minimum clearance, with a sample timestamp strictly later than approval. Timeout, invalid readings, stale readings, and a person in the path all cause denial.

The separate approach comparison can pass Python-approved cases to an optional local Rust CBF example. Python denies the 200 mm person case before delegation. Rust independently filters the 700 mm case, and the approach comparison vetoes that request because the filtered speed differs from the requested speed. Rust process or protocol failure denies a delegated attempt.

## Consequences

The guarded lane shows **STOP** at the commit decision, before the recorded alert. An approved command can be denied when the latest sample is unsafe or the sensor has yet to deliver a sample newer than approval. The result describes simulated motion authorization.

## Design comparison

Reusing the cached preview avoids a second read but allows approval to carry an older observation into the commit decision. Using only an age limit still accepts the frozen 1800 mm preview in the demo because it is young enough at commit. The post-approval requirement trades immediate progress for an observation from after approval.

## Implementation and verification

- [Python commit guard](../../examples/mower_challenge/guard.py#L48) and [approval, freshness, and timeline tests](../../examples/mower_challenge/test_demo.py).
- [Approach delegation](../../examples/mower_challenge/approaches.py#L76-L77), [Rust example](../../crates/aegis-cli/examples/mower_guard.rs#L43), and [delegation tests](../../examples/mower_challenge/test_approaches.py).
