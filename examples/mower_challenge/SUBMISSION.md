# Mower safety challenge submission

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
