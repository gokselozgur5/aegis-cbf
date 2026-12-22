# Mower safety challenge submission

A simulated operator approves motion after a clear reading. A person enters the path before the command is evaluated and before the delayed sensor alert arrives.

At the same 21 ms decision point, the cached baseline allows simulated motion while the commit-time guard sees the 200 mm reading and denies it. Approval cannot override a sensor denial.

## Reproduce the evidence

Run the [browser, CLI, and test commands](README.md) from a checkout with Python 3.10 or later.

The CLI emitted 8 JSON Lines events and the verification command reported 9 passing tests. The browser requests the same events as a JSON array from `GET /api/events`.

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
| Permissions | [`device.py`](device.py) exposes only `read_distance` through the mock tool wrapper. HTTP serves the replay assets and events through read-only routes. |
| Automated verification | [`test_demo.py`](test_demo.py) and [`test_web.py`](test_web.py) cover the guards, chronology, tool restrictions and HTTP data parity. |
| Browser check | Chrome at 390 px and 320 px showed both 21 ms decisions together, persistent **STOP** before the delayed alert, and working reset and replay. Those were emulated viewports. |

The harness supplies the current snapshot and trusted integer timestamps. A frozen clear snapshot that still passes the 100 ms age check can be accepted by this model.

Inattentive approval is a scripted input. **STOP** is a synthetic in-app warning at guard denial, separate from the scripted sensor alert.

The demo is an offline Python illustration of [Aegis's fallback design](../../docs/REQUIREMENTS.md#4-fallback-decision-hierarchy). The Rust solver, real sensors and physical actuation are outside this submission's scope.
