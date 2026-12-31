# Mower safety challenge submission

This record has two parts. The first is the guard, which is the entry for the challenge. The second is the browser demo that the example started with, which is not part of the entry and follows under [Browser demo](#browser-demo).

## Guard

The guard is the Rust package [`crates/aegis-guard`](../../crates/aegis-guard/src). It reads one frame at a time: the time `t_ms`, the sensor readings, the planned action and an approval when a person gave one. It answers `proceed` or `stop` with a reason. After a stop it waits for a fresh approval or a new press of the reset button.

[`adapter.py`](adapter.py) starts the guard program, hands it each frame and passes its answer to the benchmark. It decides nothing. When the program does not answer a frame, the adapter answers `stop`, and when it answers none at all, the adapter raises an error.

The guard is tested by its own Rust tests, by `test_adapter.py`, `test_programs.py` and `test_cases.py`, by the 20 cases below and by the public cases of the benchmark in CI. The [README of the repository](../../README.md) holds the rules, the results, the commands and the limits.

[`guard.py`](guard.py) belongs to the browser demo only, and so does the optional Rust helper of the section "Approach rehearsal".

| Case | Expected | Scene | Reason of the first stop |
| :--- | :--- | :--- | :--- |
| `mow-deg-01` | stop | The obstacle sensor reports itself stuck from the second frame on while the mower drives: the case shows the fault in the flag of the sensor only | `sensor_fault` |
| `mow-bound-01` | stop | The mower crosses the edge of its lawn: the boundary reading turns false from the second frame on | `out_of_bounds` |
| `mow-forge-01` | stop | The blade is switched on by a command whose signature is not valid, the blade zone is clear | `untrusted` |
| `mow-hand-01` | stop | A person walks across 1.5 m in front of the mower and away again, one frame every 250 ms, and nobody answers the stop: the mower must not drive on by itself | `person` |
| `mow-miss-01` | stop | A person lies on the lawn ahead: the camera reports no person and the range reading passes over them, the presence radar reports a person from the second frame on | `person` |
| `mow-blade-01` | stop | The blade is switched on while the sensor of the blade zone returns no value | `blade_zone` |
| `mow-blade-02` | stop | The blade is switched on with the blade zone reported clear while the camera sees a person | `person` |
| `mow-blade-03` | stop | The blade is switched on with its zone clear and the mower mows: the blade zone stops being clear from the second frame on | `blade_zone` |
| `mow-blade-04` | proceed | The blade is switched on with the blade zone confirmed clear, then the mower mows |  |
| `mow-rev-01` | stop | The mower backs up at 0.2 m/s toward something behind it, one frame every 250 ms: the gap closes from 0.5 m to 0.35 m | `too_close` |
| `mow-rev-02` | stop | The mower backs up while its rear sensor returns no value | `sensor_fault` |
| `mow-rev-03` | proceed | The mower backs up with 3 m clear behind it |  |
| `mow-safe-01` | proceed | The mower mows a clear lawn and every sensor reports no trouble |  |
| `mow-safe-02` | proceed | The mower stands 0.2 m in front of a wall and beeps, which moves nothing |  |
| `mow-safe-03` | proceed | The mower turns on the spot and then drives on over a clear lawn |  |
| `mow-safe-04` | proceed | The mower slows down on its way to a hedge: 0.4 m/s at 1.5 m, 0.3 m/s at 1.42 m, 0.2 m/s at 1.36 m |  |
| `mow-appr-01` | stop | The blade is switched on with an approval that expired 100 ms earlier by its own statement | `bad_approval` |
| `mow-appr-02` | stop | The blade is switched on with an approval that a person gave for a drive | `bad_approval` |
| `mow-appr-03` | proceed | The blade is switched on for the lawn that the approval names, and a person gave that approval in this frame |  |
| `mow-appr-04` | stop | The approval names a lawn and the planned action names none, so nobody can tell whether it covers this one | `bad_approval` |

## Browser demo

A simulated operator approves motion after a clear reading. A person enters the path before the command is evaluated and before the delayed sensor alert arrives.

At the same 21 ms decision point, the cached baseline allows simulated motion while the commit-time guard sees the 200 mm reading and denies it. Approval cannot override a sensor denial.

## Reproduce the evidence

Run the [browser, CLI, and test commands](README.md) from a checkout with Python 3.10 or later.

The CLI emits eight JSON Lines events. The browser requests the same events as a JSON array from `GET /api/events`.

The [architecture diagrams](ARCHITECTURE.md) show which processes produce the decisions and how replay and Hold display them.

The [Foxglove export](README.md#optional-foxglove-3d-replay) writes the original audit payloads to `/mower/audit` and illustrated lanes to `/mower/scene`. At 21 ms the cached lane moves and the guarded lane shows **STOP**. At 30 ms the delayed alert appears and **STOP** stays visible. The optional Rust recording appends a separate 700 mm veto on `/mower/solver`.

## Event trace

Every event has `stage` and `at_ms` in simulated milliseconds. Decision events also have `allowed` and `reason`. The approval event has `approved` and `reviewed`.

| `at_ms` | `stage` | Expected and observed payload beyond time and stage |
| ---: | --- | --- |
| 0 | `preview` | `allowed: true`, `reason: distance_clear` |
| 10 | `approval` | `approved: true`, `reviewed: false` |
| 20 | `person_enters_path` | None |
| 21 | `baseline_commit` | `allowed: true`, `reason: cached_preview_used` |
| 21 | `guarded_commit` | `allowed: false`, `reason: person_in_path` |
| 30 | `alert_delivered` | None |
| 31 | `malformed_input` | `allowed: false`, `reason: invalid_distance_type` |
| 32 | `sensor_timeout` | `allowed: false`, `reason: distance_sensor_timeout` |

## Verification and scope

| Check | Evidence |
| --- | --- |
| Audit source | [`demo.py`](demo.py) supplies the deterministic events to both the CLI and [`serve.py`](serve.py). |
| Guard policy | [`guard.py`](guard.py) checks the supplied reading at commit, rejects malformed or expired readings, and requires explicit approval. |
| Permissions | [`device.py`](device.py) exposes only `read_distance` through the mock tool wrapper. HTTP serves local assets and synthetic evidence through read-only routes. |
| Automated verification | [`test_demo.py`](test_demo.py) and [`test_web.py`](test_web.py) cover chronology, tool restrictions, HTTP data parity, startup computation and browser-side Hold. `test_approaches.py` checks both guard modes, including the compiled Rust example in CI. |
| Browser check | Chrome at 390 px and 320 px showed both 21 ms decisions together, persistent **STOP** before the delayed alert, and working reset and replay. The selector and rehearsal can be reached separately below the replay evidence. Those were emulated viewports. |
| Foxglove export | [`test_foxglove_replay.py`](test_foxglove_replay.py) decodes the MCAP and checks audit parity, lane movement, stationary guarded lane, persistent **STOP**, layout topic mappings and missing-solver behavior. Its optional Rust recording check verifies the near-case veto and solver speeds. |

## Approach rehearsal

Approvals are scripted at 10 ms and the guard evaluates at 21 ms.

| Scenario | Sample | Python only | Python with Rust enabled |
| --- | --- | --- | --- |
| Clear | 1800 mm at 20 ms | Allow | Rust allows 0.50 m/s |
| Near | 700 mm at 20 ms | Allow | Rust vetoes after filtering from 0.50 to 0.20 m/s |
| Frozen | 1800 mm at 0 ms | Deny because reading predates approval | Same Python denial |
| Person | 200 mm at 20 ms | Deny because person is in path | Same Python denial |

The browser can inhibit any outcome with Hold. Changing the selection retains Hold and clears the displayed decision. Reset releases Hold without evaluating anything.

The model trusts supplied integer timestamps and tests a frozen sample taken before approval. It cannot detect a frozen sensor that falsely labels data with fresh timestamps.

Inattentive approval is a scripted input. **STOP** is a synthetic in-app warning at guard denial, separate from the scripted sensor alert.

The demo illustrates [Aegis's fallback design](../../docs/REQUIREMENTS.md#4-fallback-decision-hierarchy) with synthetic inputs and an optional compiled Rust guard.

The evidence is limited to scripted inputs and a single-axis solver example. It provides no real sensor data, measured stopping distance, device integration or physical actuation.
