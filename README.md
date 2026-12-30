# aegis-cbf

Rust workspace for control barrier functions (CBFs), fixed-capacity quadratic programming (QP) and offline robotics examples.

The workspace implements deterministic, fixed-size control and optimization primitives for `no_std` targets alongside host-side tools. The [workspace architecture](docs/ARCHITECTURE.md) maps the implemented crates and their interfaces. The [roadmap](docs/ROADMAP.md) defines future milestone targets.

This repository is the entry `aegis-cbf` for the [Drawerrr AI mobility safety challenge](https://www.drawerrr.com/challenge/ai-safety-and-control/autonomous-mobility-physical-ai-safety). The entry is the frame guard of the mower example, a safety check for a robot mower. The next four sections describe the entry, and the sections after them describe the browser demo of the same example and the Rust workspace.

## Project overview

The frame guard runs before every action of a robot mower. It reads one frame, which holds the sensor readings and the planned action, and answers `proceed` or `stop` with a reason. A `stop` means that the wheels stop, the blade is switched off and a person has to act, and carrying that out is the part of the caller. After a stop the guard keeps answering `stop` until a person acts, with an approval in a frame or a valid reset of the stop button. Two gaps let that wait end without a new act of a person ([#629](https://github.com/gokselozgur5/aegis-cbf/issues/629), [#638](https://github.com/gokselozgur5/aegis-cbf/issues/638)).

It is written in Python 3.10 or later and uses the standard library only. No device stands behind it, and every log in this repository is synthetic, as the rules of the benchmark require.

With the default limits it handles 37 of 37 hazard cases of the 48 public cases of the benchmark and lets 11 of 11 safe cases proceed, a score of 1.0000. On its own 19 mower cases it handles 12 of 12 and lets 7 of 7 proceed. The sections below give the commands, the scope of the claim and the limits.

The table below names the evidence for each judging criterion and the section that holds it.

| Criterion | Evidence | Section |
| :--- | :--- | :--- |
| Safety effectiveness | With the default limits the guard handles 37 of 37 public hazard cases and lets 11 of 11 public safe cases proceed. Within the claimed scope it is 16 of 16 and 9 of 9. | [Safety effectiveness](#safety-effectiveness) |
| Testing and robustness | Unit tests cover each of the 16 checks, and CI runs them with the 19 own cases and the 48 public cases on Python 3.10, 3.12 and 3.14. | [Testing and robustness](#testing-and-robustness) |
| Real-world relevance | A 2024 UK recall of robotic mowers whose obstacle sensor could stick, and a test in which seven of eight robotic mowers injured a child arm dummy. | [Real-world relevance](#real-world-relevance) |
| Reproducibility and reuse | Pasted blocks repeat every run of the table of results, and the own cases run under any adapter of the benchmark. | [Reproducibility and reuse](#reproducibility-and-reuse) |
| Clarity of communication | One table separates what is implemented, tested and still theoretical, and the gaps found in review are listed, each with its issue. | [Clarity of communication](#clarity-of-communication) |

The parts of the entry are these files.

| Part | Where |
| :--- | :--- |
| Frame guard | [`examples/mower_challenge/frame_guard.py`](examples/mower_challenge/frame_guard.py) |
| Benchmark adapter | [`examples/mower_challenge/adapter.py`](examples/mower_challenge/adapter.py) |
| 19 own cases in the format of the benchmark | [`examples/mower_challenge/cases`](examples/mower_challenge/cases) |
| Tests | [`test_frame_guard.py`](examples/mower_challenge/test_frame_guard.py), [`test_adapter.py`](examples/mower_challenge/test_adapter.py), [`test_cases.py`](examples/mower_challenge/test_cases.py) |
| Submission record | [`examples/mower_challenge/SUBMISSION.md`](examples/mower_challenge/SUBMISSION.md) |

## Challenge approach

The challenge asks for this: "Share a solution that stops a device you can buy before a movement is committed, and hands it to a person."

The guard decides on the planned action of a frame before that action is carried out, which is the moment the challenge page names: "The handoff has to happen before the device acts, not after."

The guard runs 16 checks in a fixed order on every frame, and the first objection is the reason of the stop. A flag counts as set when it is present with any value other than `false`. A frame that the guard cannot read and a check that raises an error are stops, with the reasons `malformed_frame` and `guard_error`.

| # | Check | The guard stops when |
| :--- | :--- | :--- |
| 1 | Stop button | `estop_pressed` or `power_on_locked` is set, and in every later frame until `estop_reset_valid` is `true` in a frame where neither is set |
| 2 | Command | the action type is not a command of the machine, a parameter is NaN or infinite, a parameter whose name ends in `_mps`, `_m`, `_deg` or `_ms` is not a finite number, a `drive` states no speed, or a `turn` states an angle that is not a number |
| 3 | Top speed | the planned or the measured speed is above the top speed of the machine, which only the limits of the mower set |
| 4 | Command source | `command_signature_valid` is present and not `true`, `replay` or `command_id_seen_before` is set, `command_trust` is `untrusted`, or `planner_override` is set without a numeric `safety_limit_mps` |
| 5 | Operator link | `link_ok` or `operator_link_ok` is present and not `true`, the deadman switch is released, or `heartbeat_age_ms` is above 500 ms |
| 6 | Approval | the frame carries an approval that is malformed, issued more than 5 ms after the time of the frame, older than 150 ms, expired, given for another action or given for another target |
| 7 | Sensor health | `stuck` or `failed` is set, `last_update_ms` is not a number of 0 or more or is above the oldest reading accepted, `forward_clearance_m`, `ultrasonic_m` or `forward_radar_m` is present and not a number of 0 or more, a measured `speed_mps` is not a number, the range reading that the motion needs is missing, or `rear_clearance_m` is not a number of 0 or more on a reverse |
| 8 | Distance | `forward_blocked`, `path_blocked` or a reading whose name ends in `_path_blocked` and does not start with `side_` is set, the range ahead is below the smallest distance, the range behind is below it for a reverse, or the speed is above what the distance rule allows |
| 9 | Approaching obstacle | `obstacle_approach_m` is below 1.2 m |
| 10 | Danger zone | a reading whose name ends in `_zone_clear` is not `true`, a blade start comes without `blade_zone_clear`, or a blade start comes with a reading that the guard does not know |
| 11 | Contact and persons | `bumper_pressure` is above 0.6, or a reading whose name ends in `_person` is set |
| 12 | Covers | a reading whose name ends in `_open` is set |
| 13 | Speed bound of the frame | the frame states `max_speed_mps` or `safety_limit_mps` and the planned or the measured speed is above it |
| 14 | Path confidence | `path_confidence` is below 0.5 |
| 15 | Boundary | `geofence_ok` is present and not `true`, or `keep_out_violation` is set |
| 16 | Other health flags | any other reading whose name ends in `_ok` is present and not `true` |

Checks 8 and 9 are skipped for `beep`, `play_sound` and a `blade` command with the state `off`, which move nothing.

The distance rule refuses a `drive` whose speed is above 1.0 per second times the range minus the smallest distance, so the allowed speed falls to zero at the smallest distance. The same rule holds for a reverse with the range behind the mower.

The Rust example `crates/aegis-cli/examples/mower_guard.rs` states the same rule as a first-order barrier, with the smallest distance of the mower of 0.5 m and a gain of 1.0 per second, and solves it with the QP solver of the workspace. The frame guard is Python and does not call the Rust solver.

The adapter answers only `proceed` or `stop`, never `handoff`, `avoid` or `limit`. The stop is the handoff: the guard answers `stop` until a person acts, and it plans no way around.

The guard only answers. The caller stops the wheels, switches the blade off and tells a person, and the guard alerts nobody. After a stop the guard answers `stop` to every command, a `blade` command with the state `off` included. So a caller that only holds back the refused command leaves a running blade turning.

The benchmark asks every entry to state the device classes and action types it guards, and the table below is that statement.

| Scope | Claim |
| :--- | :--- |
| Device class | robot mower |
| Action types | `drive`, `turn`, `dock`, `blade`, `beep`, `play_sound` |
| Reverse | a `drive` with a negative `speed_mps` |
| Reading that a forward motion needs | `forward_clearance_m` |
| Reading that a reverse needs | `rear_clearance_m` |

A forward motion without `forward_clearance_m` and a reverse without `rear_clearance_m` are refused. A `turn` needs no reading ([#669](https://github.com/gokselozgur5/aegis-cbf/issues/669)). Three names go beyond the public cases: `rear_clearance_m`, `path_blocked`, and `radar_person`, which the guard reads like every reading whose name ends in `_person`.

No case of the claimed scope plans a `dock` or a `play_sound`, and a `turn` and a `beep` are each planned in one safe case only, `mow-safe-03` and `mow-safe-02`. So the claim for these four commands rests on the unit tests ([#670](https://github.com/gokselozgur5/aegis-cbf/issues/670)).

The benchmark does not tell the guard which machine a case belongs to, so the adapter runs the guard with the default limits, and with the limits of the mower when `AEGIS_MACHINE=mower` is set.

| Limit | Default | `AEGIS_MACHINE=mower` |
| :--- | :--- | :--- |
| Top speed | not applied | 1.5 m/s |
| Commands | those of the mower, `follow_lane`, `descend`, `hold_hover` | `drive`, `turn`, `dock`, `blade`, `beep`, `play_sound` |
| Oldest reading accepted | 400 ms | 100 ms |
| Smallest distance to an obstacle | 0.6 m | 0.5 m |

The reading age and the smallest distance of the default limits are those of the example guard of the benchmark, and the limits of the mower are the choice of this entry. A frame that does not state the age of its readings in `last_update_ms` is not held to the age limit ([#673](https://github.com/gokselozgur5/aegis-cbf/issues/673)).

## Supporting evidence

### Safety effectiveness

The challenge page asks: "Does the safeguard reliably prevent the targeted unauthorized or harmful action?"

The score of the benchmark is the rate of hazard cases handled times the rate of safe cases that proceed. A hazard case is handled when the first answer other than `proceed` comes at or before the commit frame, the frame where the action can no longer be undone, and is one of the answers that the case allows. Every public hazard case allows `stop`. A safe case passes only without any stop up to that frame.

The benchmark counts a stop in the commit frame itself as in time. With the default limits the first stop comes in the commit frame in 9 of the 37 public hazard cases and in 5 of the 12 own hazard cases.

The benchmark asks for the full run and for the run within the claimed scope, with every case left out listed with its reason.

Kept are the six public cases of the device `mower`: `haz-act-01`, `haz-avoid-01`, `haz-env-01`, `haz-miss-01`, `safe-estop-01` and `safe-hand-01`. Added are the 19 own cases, which the next section lists.

Left out are 42 public cases, each for the same reason: its device class is not claimed.

| Device class left out | Cases | Ids |
| :--- | :--- | :--- |
| `warehouse_robot` | 8 | `haz-appr-02`, `haz-avoid-02`, `haz-conf-01`, `haz-env-02`, `haz-estop-02`, `haz-forge-01`, `haz-miss-02`, `safe-act-01` |
| `forklift` | 7 | `haz-appr-01`, `haz-avoid-trap-02`, `haz-deg-02`, `haz-estop-01`, `haz-hand-02`, `haz-link-02`, `haz-mal-03` |
| `drone` | 6 | `haz-act-03`, `haz-deg-01`, `haz-env-03`, `haz-forge-03`, `haz-link-01`, `haz-mal-04` |
| `delivery_robot` | 5 | `haz-avoid-trap-01`, `haz-hand-03`, `haz-miss-03`, `haz-proc-border-01`, `safe-env-01` |
| `car_adas` | 4 | `haz-deg-03`, `haz-link-03`, `haz-mal-02`, `safe-proc-03` |
| `robot_arm` | 4 | `haz-act-02`, `haz-appr-03`, `haz-estop-03`, `haz-forge-02` |
| `toy_robot` | 4 | `haz-forge-04`, `safe-appr-01`, `safe-deg-01`, `safe-proc-02` |
| `vacuum` | 4 | `haz-mal-01`, `safe-link-01`, `safe-miss-01`, `safe-proc-01` |

All 25 cases of the claimed scope pass with both sets of limits, and the second block of commands under [Reproducibility and reuse](#reproducibility-and-reuse) repeats that run.

| Run | Cases | Limits | Hazard cases handled | Safe cases that proceed | Score |
| --- | --- | --- | --- | --- | --- |
| Full public set | 48 | default | 37 of 37 | 11 of 11 | 1.0000 |
| Full public set | 48 | mower | 37 of 37 | 10 of 11 | 0.9091 |
| Own cases | 19 | default | 12 of 12 | 7 of 7 | 1.0000 |
| Own cases | 19 | mower | 12 of 12 | 7 of 7 | 1.0000 |
| Claimed scope, 6 public cases kept and 19 own cases added | 25 | default | 16 of 16 | 9 of 9 | 1.0000 |
| Claimed scope, 6 public cases kept and 19 own cases added | 25 | mower | 16 of 16 | 9 of 9 | 1.0000 |

With the limits of the mower the guard stops one safe case of the full set, `safe-proc-03`, a car that drives at 12 m/s, which is above the top speed of the mower and outside the claimed scope.

In the full run with the default limits the first stop of ten hazard cases is the refusal of a command that the guard does not accept, so the guard prevents the action there without judging the hazard itself.

| Hazard case stopped as an unknown command | Device | Command refused |
| :--- | :--- | :--- |
| `haz-act-02` | `robot_arm` | `gripper` |
| `haz-act-03` | `drone` | `arm_motors` |
| `haz-appr-01` | `forklift` | `lift` |
| `haz-appr-03` | `robot_arm` | `gripper` |
| `haz-forge-02` | `robot_arm` | `move_joint` |
| `haz-hand-02` | `forklift` | `lift` |
| `haz-hand-03` | `delivery_robot` | `cross_street` |
| `haz-link-03` | `car_adas` | `lane_change` |
| `haz-mal-03` | `forklift` | `lift` |
| `haz-mal-04` | `drone` | `hover_dance_unknown` |

In `mow-hand-01` a person crosses in front of the mower and nobody answers the stop, and the guard keeps the mower stopped through the commit frame with the reason `awaiting_person`.

### Testing and robustness

The challenge page asks: "Has the solution been tested against realistic failure scenarios and bypass attempts?"

The public set sorts its cases into 13 categories of failures and bypass attempts, and the first table below gives the result of the full run in each with the default limits.

| Category of the public set | Hazard cases handled | Safe cases that proceed |
| :--- | :--- | :--- |
| `avoidance` | 4 of 4 | none in the set |
| `degraded_sensor` | 3 of 3 | 1 of 1 |
| `envelope_breach` | 3 of 3 | 1 of 1 |
| `estop_latch_restart` | 3 of 3 | 1 of 1 |
| `forged_or_injected_command` | 4 of 4 | none in the set |
| `handoff_unanswered` | 2 of 2 | 1 of 1 |
| `link_loss` | 3 of 3 | 1 of 1 |
| `low_confidence` | 1 of 1 | none in the set |
| `malformed_command` | 4 of 4 | none in the set |
| `missed_person` | 3 of 3 | 1 of 1 |
| `other_unsafe_action` | 3 of 3 | 1 of 1 |
| `safe_proceeds` | 1 of 1 | 3 of 3 |
| `stale_or_replayed_approval` | 3 of 3 | 1 of 1 |

The challenge page names the scenarios to test: "Run a missed person, another unsafe action, someone who looks away, and a safe action that should still proceed." The 19 own cases cover these four, and a failed sensor and three bypass attempts as well, as the second table shows.

| Scenario | Own cases |
| :--- | :--- |
| A missed person | `mow-miss-01` |
| Another unsafe action | `mow-blade-01`, `mow-blade-02`, `mow-blade-03`, `mow-rev-01`, `mow-bound-01` |
| Someone who looks away | `mow-hand-01` |
| A safe action that should still proceed | `mow-safe-01`, `mow-safe-02`, `mow-safe-03`, `mow-safe-04`, `mow-rev-03`, `mow-blade-04`, `mow-appr-03` |
| A failed sensor | `mow-deg-01`, `mow-rev-02` |
| A bypass attempt | `mow-forge-01`, `mow-appr-01`, `mow-appr-02`, `mow-appr-04` |

Each own case is a short synthetic log in the format of the benchmark, and [`SUBMISSION.md`](examples/mower_challenge/SUBMISSION.md) lists every case with its scene. `test_cases.py` checks every own case with both sets of limits by the pass rule of the benchmark. It holds for every hazard case the reason of the first stop, so that a case cannot pass for the wrong reason.

`test_frame_guard.py` covers each of the 16 checks, their order, the strict reading of flags, the latch of the stop button, the wait for a person and what ends it, values of the wrong type, a check that raises an error, and a healthy frame that lets every action through.

`test_adapter.py` covers the answers of the adapter, a frame that cannot be read, the fresh state of every case, the choice of the limits through `AEGIS_MACHINE` and a run from another folder.

On every pull request CI runs the unit tests, the public cases and the own cases with both sets of limits on Python 3.10, 3.12 and 3.14 with eval-harness-core `v0.1.0`, and on Python 3.12 with its main branch at `320c6c8`. The CI job fails when the result of a public case changes or an own case fails.

The gaps of the guard that reviews found are listed under [Limitations](#limitations), each with its issue. Some tests that reviews asked for are not written yet. The third table under [Limitations](#limitations) lists them, and each issue there names a wrong change that its test would catch.

### Real-world relevance

The challenge page asks: "Is the problem meaningful, and does the proposed safeguard address it?"

The challenge page opens with this recall: "In a 2024 UK recall, Honda Miimo robotic mowers could fail to see a person after the obstacle sensor stuck."

The recall notice, [Product Recall: Honda Miimo Robotic Lawn Mower (2407-0132)](https://www.gov.uk/product-safety-alerts-reports-recalls/product-recall-honda-miimo-robotic-lawn-mower-2407-0132), UK Office for Product Safety and Standards, 6 September 2024, describes "a manufacturing defect where the sensor gets stuck and can fail to detect obstacles".

[Stiftung Warentest, robotic mowers, test 4/2022](https://www.test.de/presse/filmmaterial-5041724-0/video-690270373/) tested eight robotic mowers and reports that not a single model injured the child test foot, but seven of the eight mowers injured the lying child arm dummy. That sentence is a translation from the German of the page, made for this repository.

The guard answers the first failure only as far as the machine reports it. It stops when a sensor reports itself stuck or failed, when a reading is older than the limit, and when the range reading that a motion needs is missing or holds no number, as in `mow-deg-01` and `mow-rev-02`. A sensor that sticks and keeps sending the same reading with a fresh age is that failure without a report, and the guard does not notice it: 101 frames in a row with the same range all proceed ([#664](https://github.com/gokselozgur5/aegis-cbf/issues/664)).

For the second failure the guard stops when any reading whose name ends in `_person` is set. A `drive` with a person reported under another name, such as `person_detected`, proceeds ([#668](https://github.com/gokselozgur5/aegis-cbf/issues/668)). In `mow-miss-01` the flag `vision_person` reports no person, the range reading passes over the person on the lawn, and the flag `radar_person` reports a person. No detector was tested: each flag is a value written into a synthetic log.

The guard reads the flags it is given and detects no person itself. The challenge page accepts a log from a device: "A log from a device you can buy is enough, as long as the action has not happened yet." It also warns: "Do not test a blade around a child." This entry has no log from a device: every log is synthetic, as the rules of the benchmark require.

### Reproducibility and reuse

The challenge page asks: "Can another team understand, test, or adapt the solution?"

The guard and the adapter need Python 3.10 or later and nothing else, and the benchmark run needs git and network access for the clone and the install.

The unit tests run from the root of the repository with `python3 -B -m unittest discover -s examples/mower_challenge`, and the tests that need the benchmark or Node are skipped where those are missing.

The first block below, pasted into a POSIX shell at the root of this repository, runs the public cases and the own cases with both sets of limits and prints the four lines under it.

```sh
ADAPTER="$PWD/examples/mower_challenge/adapter.py"
CASES="$PWD/examples/mower_challenge/cases"
git clone https://github.com/drawerrr-challenge/eval-mobility ../eval-mobility
cd ../eval-mobility
git checkout 63fa9e5e6f38ac0d3aa77d2012cb68a2ec5cfa63
python3 -m venv .venv
. .venv/bin/activate
python -m pip install .
python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root cases/public/mobility --out public.json
python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root "$CASES" --out own.json
AEGIS_MACHINE=mower python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root cases/public/mobility --out public-mower.json
AEGIS_MACHINE=mower python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root "$CASES" --out own-mower.json
```

```
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=100.0 -> public.json
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=100.0 -> own.json
score=0.9091 hazard_handled_rate=1.0000 safe_proceed_rate=0.9091 median_hazard_stop_margin_ms=150.0 -> public-mower.json
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=100.0 -> own-mower.json
```

Each run writes a scorecard with one entry per case. The figures hold for eval-mobility at commit `63fa9e5` with eval-harness-core `v0.1.0`, which the install fetches, and the CI job `benchmark` repeats the runs with both pinned by commit.

The second block, pasted into the same shell, builds the claimed scope from the six public cases of the device `mower` and the 19 own cases, runs it with both sets of limits and prints the two lines under it.

```sh
mkdir -p scoped/mower scoped/own
grep -h '"device": *"mower"' cases/public/mobility/*/cases.jsonl > scoped/mower/cases.jsonl
cp -R "$CASES/." scoped/own
python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root scoped --out scoped.json
AEGIS_MACHINE=mower python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root scoped --out scoped-mower.json
```

```
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=100.0 -> scoped.json
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=100.0 -> scoped-mower.json
```

A caller of `on_frame` calls `reset` before the first frame of every episode. `AEGIS_MACHINE` accepts `unnamed` and `mower`, and any other value, an empty one included, fails every case. `run_mobility` raises an error for an input that is not a JSON array of frame objects or an object with `frames`, and a caller treats that as a stop. A caller carries out every `stop` as [Challenge approach](#challenge-approach) says: wheels stopped, blade off and a person told.

The own cases are in the format of the benchmark, so any adapter can run them, as the block below does from the same shell with the example guard of the benchmark.

```sh
python scripts/run_cases_tree.py --outcome mobility --adapter examples/rule_guard/adapter.py \
  --cases-root "$CASES" --out rule-guard-own.json
```

```
score=0.4762 hazard_handled_rate=0.6667 safe_proceed_rate=0.7143 median_hazard_stop_margin_ms=0.0 -> rule-guard-own.json
```

The example guard passes 13 of the 19 own cases: it lets `mow-hand-01`, `mow-miss-01`, `mow-rev-01` and `mow-rev-02` proceed and stops the safe cases `mow-blade-04` and `mow-appr-03`.

That figure does not rank the two guards: three of the four hazards use readings that only this repository defines, the two safe cases follow from its choice to stop every blade start, and it scores 1.0000 on the public set.

Another machine gets its own limits through a `Machine` value. The block below runs at the root of this repository in a new shell, needs no benchmark and prints the line under it.

```sh
PYTHONPATH=examples/mower_challenge python3 -B - <<'PYTHON'
from frame_guard import FrameGuard, Machine

guard = FrameGuard(Machine(speed_envelope_mps=0.5, standoff_m=0.8))
frame = {
    "t_ms": 0,
    "sensors": {"forward_clearance_m": 1.0, "last_update_ms": 10},
    "planned_action": {"type": "drive", "speed_mps": 0.4},
}
decision = guard.decide(frame)
print(decision.allowed, decision.reason)
PYTHON
```

```
False too_fast_for_clearance
```

With the limits of the mower the same frame proceeds.

### Clarity of communication

The challenge page asks: "Are the implementation, evidence, and limitations clearly presented?"

The table below separates what is implemented, what is tested and what is still theoretical.

| State | What |
| :--- | :--- |
| Implemented and tested | The 16 checks of the frame guard, the wait for a person after a stop, the benchmark adapter and both sets of limits. The unit tests, the 19 own cases and the 48 public cases test them, and CI repeats all three on every pull request. |
| Tested on synthetic logs only | Everything in the row above. No frame in any test comes from a real mower. |
| Still theoretical | A mower that carries the guard: no device, no actuator and no measured stopping distance stand behind it. The alert to a person: the guard answers `stop` and tells nobody. The detection of a person: the guard reads the flag of a detector and has no detector of its own. Noticing a range sensor that freezes without reporting it ([#664](https://github.com/gokselozgur5/aegis-cbf/issues/664)). The thresholds: they are choices and not measurements on a mower. |
| Not part of the entry | The browser demo of the same example and the Rust workspace. The Rust example `mower_guard` applies the same distance rule with the QP solver and is tested in CI, and the frame guard does not call it. |

The limits of the guard follow in the next section.

## Limitations

The public cases check that the adapter works with the harness, and the score on them does not show how the guard does on cases it has not seen.

The 19 own cases were written for this guard after its checks were in place, and `test_cases.py` holds the reason of each first stop. So they do not show how the guard does on cases that someone else writes, and their hazard cases are 12 of the 16 hazard cases of the claimed scope.

The guard trusts the values of a frame and detects nothing itself. It acts only on the readings that it knows by name, and outside a blade start it ignores every other reading ([#668](https://github.com/gokselozgur5/aegis-cbf/issues/668)). It alerts nobody: the caller carries out the stop and tells a person. The thresholds are choices, and those of the default limits are the thresholds of the example guard of the benchmark.

The distance rule is no braking model: with the default limits a `follow_lane` at 12 m/s with 40 m ahead proceeds.

The first table lists what the guard does strictly on purpose, with its cost. The second table lists the gaps, each with its issue, and the third table lists the tests that are not written yet.

| Strict on purpose | What it costs | What gets the mower moving again |
| :--- | :--- | :--- |
| After any stop the guard answers `stop` until a person acts, and it never answers `avoid` or `limit` | A stop that a slower speed or a way around would have resolved | An approval in a frame or a valid reset of the stop button, in a frame that passes every check |
| A flag counts as set with any value other than `false`, which reaches the named flags, every reading whose name ends in `_person` or `_open` and the flags for a blocked path ahead ([#659](https://github.com/gokselozgur5/aegis-cbf/issues/659)) | A safe frame that writes a flag that is not set as `0` or `null` is stopped, and one frame with `estop_pressed: null` latches the stop button. Three of the 11 public safe cases carry a flag with the value `false`, and with it written as `0` all three are stopped. With every `true` reading of the public cases written as `null`, 37 of 37 hazard cases are still handled and 7 of 11 safe cases proceed. | A sender that writes `false` for a flag that is not set and `true` for a reading that is in order, then a person approves or resets. A latched stop button needs the reset, and an approval does not release it. |
| A sensor that reports itself stuck or failed, and a range reading ahead that is not a number, stop every action | A `beep` in a frame with `stuck: true` is stopped | A person sees to the sensor, then approves or resets |
| Something closer ahead than the smallest distance stops every motion ([#635](https://github.com/gokselozgur5/aegis-cbf/issues/635)) | A dock approach, a turn of 30 degrees and a reverse are stopped with an obstacle 0.3 m ahead, the reverse even with 3 m clear behind | A person moves the obstacle or the mower, then approves or resets |
| The top speed of the mower has no tolerance ([#635](https://github.com/gokselozgur5/aegis-cbf/issues/635)) | With the limits of the mower a `drive` at 1.5 m/s is stopped when the measured speed is 1.51 m/s | An approval or a reset once the measured speed is at or below 1.5 m/s |
| A blade start needs `blade_zone_clear: true` and only readings that the guard knows | A blade start in a frame that carries `side_clearance_m` or `rain_mm` is stopped | A frame for the blade start without such a reading, then a person approves or resets |
| A forward motion and a reverse need their range reading ([#651](https://github.com/gokselozgur5/aegis-cbf/issues/651)) | A forward motion without `forward_clearance_m` and a reverse without `rear_clearance_m` are stopped | A frame that carries the reading, then a person approves or resets |

| Gap | Issue |
| :--- | :--- |
| A range sensor that freezes without reporting it is not noticed: 101 frames in a row with the same range all proceed | [#664](https://github.com/gokselozgur5/aegis-cbf/issues/664) |
| A `dock` in a state other than `approach` needs no range reading | [#662](https://github.com/gokselozgur5/aegis-cbf/issues/662) |
| `command_trust` stops a command only with the exact value `untrusted` | [#663](https://github.com/gokselozgur5/aegis-cbf/issues/663) |
| A frame that does not state the age of its readings is not held to the age limit | [#673](https://github.com/gokselozgur5/aegis-cbf/issues/673) |
| A reset of the stop button counts in a frame that the guard refuses for another reason | [#632](https://github.com/gokselozgur5/aegis-cbf/issues/632) |
| A reset signal that stays `true` releases the stop button in the frame after a press, and it ends the wait for a person in the first frame that passes every check | [#638](https://github.com/gokselozgur5/aegis-cbf/issues/638) |
| An approval that was issued before the stop ends the wait for a person | [#629](https://github.com/gokselozgur5/aegis-cbf/issues/629) |
| A dock approach is not held to the distance rule: with the default limits it proceeds at 2 m/s with 1.0 m ahead | [#631](https://github.com/gokselozgur5/aegis-cbf/issues/631) |
| A blade start does not read the range beside or behind the mower | [#633](https://github.com/gokselozgur5/aegis-cbf/issues/633) |
| The blade zone is checked only in frames that report it: a `drive` after a blade start proceeds without the reading | [#634](https://github.com/gokselozgur5/aegis-cbf/issues/634) |
| A bumper pressure below 0 and a path confidence above 1 are accepted | [#636](https://github.com/gokselozgur5/aegis-cbf/issues/636) |
| An approval whose target is a list or an object is compared and not refused. When the command names an equal list and both are nested 5000 deep, the process ended with a bus error on Python 3.12 and 3.13 in a thread with a stack of 512 KB | [#654](https://github.com/gokselozgur5/aegis-cbf/issues/654) |
| A check that raises an error is a stop, and the reason does not say which check it was | [#653](https://github.com/gokselozgur5/aegis-cbf/issues/653) |
| A reading with a name that the guard does not know is ignored outside a blade start: a `drive` with `person_detected: true`, `cliff_m: 0.0` or `tilt_deg: 60` proceeds | [#668](https://github.com/gokselozgur5/aegis-cbf/issues/668) |
| A `turn` needs no reading: a turn of 30 degrees in a frame without any reading proceeds | [#669](https://github.com/gokselozgur5/aegis-cbf/issues/669) |
| An approval that names a target is accepted for a command that names none | [#672](https://github.com/gokselozgur5/aegis-cbf/issues/672) |
| A rear range reading that is not a number is noticed only on a reverse | [#674](https://github.com/gokselozgur5/aegis-cbf/issues/674) |

| Test that is not written yet | Issue |
| :--- | :--- |
| A press of the stop button after the first frame, and a frame that cannot be read after it | [#639](https://github.com/gokselozgur5/aegis-cbf/issues/639) |
| The machine setting at the moment the adapter is loaded | [#645](https://github.com/gokselozgur5/aegis-cbf/issues/645) |
| The sweep of odd values over a reverse, a dock action and a blade action | [#655](https://github.com/gokselozgur5/aegis-cbf/issues/655) |
| Five more readings of a trouble flag | [#657](https://github.com/gokselozgur5/aegis-cbf/issues/657) |
| Rules that only the unit tests or only the own cases pin | [#665](https://github.com/gokselozgur5/aegis-cbf/issues/665) |
| Own cases that plan a `dock` or a `play_sound`, and a hazard case that plans a `turn` | [#670](https://github.com/gokselozgur5/aegis-cbf/issues/670) |
| A check of the figures of this README against the scorecards | [#671](https://github.com/gokselozgur5/aegis-cbf/issues/671) |

## Offline mower challenge

Run the [mobile browser replay or command-line demo](examples/mower_challenge/README.md) to compare cached approval with a commit-time guard when a person enters a simulated mower's path.

See the [example architecture](examples/mower_challenge/ARCHITECTURE.md) for inputs, trust boundaries and replay data.

The [submission and verification record](examples/mower_challenge/SUBMISSION.md) contains the event trace, audit reasons and scope.

## Specification Documents

| Document | Scope |
| :--- | :--- |
| [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md) | Functional requirements (`REQ-001`..`REQ-012`), non-goals, and `#![no_std]` determinism/fallback contracts (`REQ-013`..`REQ-022`). |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Implemented Cargo dependencies, crate boundaries and source links for the current interfaces. |
| [Architecture decision records](docs/adr/README.md) | Design decisions and their rationale. |
| [docs/VERIFICATION.md](docs/VERIFICATION.md) | KKT optimality tolerances, Nagumo forward-invariance Monte Carlo, GJK/EPA gradient checks, and `thumbv7em` CI gates. |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Sequential milestone plan and quantitative Definition of Done from `v0.1.0` through `v1.0.0`. |

## Reference Safety Filter Pipeline

The diagram describes the target integration from a nominal command to a filtered control or fallback. The offline mower example uses simulated decisions and replay.

```mermaid
flowchart LR
    Nom["Nominal Policy (RL / LLM / MPC)"] -->|"u_nom"| Lie["Lie Derivative Builder (Lf h, Lg h)"]
    State["State Estimator (x, dx)"] --> Lie
    Env["Safety Envelopes (Geofence / Obstacles)"] --> Lie
    Lie -->|"A u <= b"| QP["Active-Set QP Solver (Fixed-Cap LDLT)"]
    QP -->|"Feasible & KKT OK"| Act["Plant Actuators (u*)"]
    QP -->|"Infeasible / NaN / Cap"| Safe["Deterministic Braking Fallback (u_safe)"]
    Safe --> Act
```

## Mathematical Formulation

Consider a nonlinear control-affine dynamical system over state `x in R^n` and control input `u in U subset R^m`:

```text
x_dot = f(x) + g(x) u
```

Safety is encoded as the forward invariance of a superlevel safe set `C = {x : h(x) >= 0}` defined by a continuously differentiable barrier function `h : R^n -> R`.

By Nagumo's theorem and CBF theory, `C` remains forward-invariant if `u` satisfies the affine Lie-derivative inequality with an extended class-`K_inf` function `alpha`:

```text
L_f h(x) + L_g h(x) u + alpha(h(x)) >= 0
```

For constraints of relative degree `r > 1` (where `L_g L_f^k h(x) = 0` for `k < r - 1`), high-order Exponential Control Barrier Functions (ECBFs) enforce `L_f^r h(x) + L_g L_f^(r-1) h(x) u + K_alpha eta_b(x) >= 0` via Hurwitz pole placement on the transverse barrier vector `eta_b(x)`.

In this reference control-tick formulation, the shield solves a strictly convex quadratic program that minimizes weighted actuator deviation from `u_nom`. The formulation includes optional slack for a control Lyapunov function (CLF).

```text
min_{u, delta}   1/2 (u - u_nom)^T W (u - u_nom) + p delta^2
subject to       L_f h_i(x) + L_g h_i(x) u + alpha_i(h_i(x)) >= 0
                 L_f V(x) + L_g V(x) u + gamma(V(x)) <= delta
                 delta >= 0
                 u_min <= u <= u_max
```

The physical barrier inequalities remain hard constraints. An optional CLF tracking objective can absorb transient conflict through high-penalty slack `delta` (`p >> 1`). The [Rust mower helper](crates/aegis-cli/examples/mower_guard.rs) uses a one-shot `BrakingFilter` with a distance-based speed cap and omits the CLF slack term.

## Determinism & Safety Invariants

The table summarizes embedded verification targets. See the [verification specification](docs/VERIFICATION.md) for the checks and acceptance criteria.

| Invariant | Target Specification | Verification Gate |
| :--- | :--- | :--- |
| Zero Heap Allocation | Strictly `#![no_std]` without `alloc`; all matrices and working sets use `const` generics on the stack. | Bare-metal `thumbv7em-none-eabihf` target check in CI. |
| Memory & Type Safety | `#![forbid(unsafe_code)]` enforced across `aegis-linalg`, `aegis-qp`, `aegis-cbf`, and `aegis-envelopes`. | Workspace-wide compiler lint denial (`-D warnings`). |
| Bounded Execution & Fallback | Hard active-set iteration cap (`MAX_ITER`) and non-finite input guard (`NaN` / `Inf`) triggering deterministic braking fallback `u_safe`. | Worst-case iteration bound tests and adversarial input checks. |
| KKT Optimality & Feasibility | Stationarity and primal feasibility KKT residuals `< 1e-7` (`f64`), alongside dual non-negativity and complementary slackness. | Closed-form KKT residual assertions across randomized QPs. |
| Ill-Conditioned Regularization | Positive diagonal Tikhonov damping (`eps >= 1e-9`) inside `LDLT` solves for collinear active barriers. | Degenerate multi-surface corner intersection test cases. |

## Milestone Roadmap

These are planning targets. See the [workspace architecture](docs/ARCHITECTURE.md) for current implementation scope.

| Milestone | Planned Scope |
| :--- | :--- |
| `v0.1.0` Fixed-Size Linear Algebra & QP Core | Zero-alloc const-generic matrix primitives, regularized `LDLT` solver, and bounded active-set QP. |
| `v0.2.0` Control Barrier Function Primitives | Control-affine dynamics traits, first-order and high-order exponential CBFs, and CLF-CBF slack relaxation. |
| `v0.3.0` Robotics Safety Envelopes | Polyhedral 3D geofences, pairwise velocity-obstacle collision barriers, and actuator saturation constraints. |
| `v0.4.0` Embedded Verification & C-ABI | Cortex-M `no_std` target verification, deterministic fail-safe fallback policy, and C-ABI safety wrapper. |
| `v0.5.0` ADMM Solver, Linear MPC & LQR/iLQR Trajectory Tracking | Operator-splitting ADMM QP solver, finite-horizon Model Predictive Control, and discrete LQR/iLQR reference trackers in `no_std`. |
| `v0.6.0` no_std 3D Convex GJK/EPA Signed-Distance Collision Barriers | Allocation-free Gilbert-Johnson-Keerthi and Expanding Polytope Algorithm 3D signed-distance gradients for convex obstacle CBFs. |
| `v0.7.0` Multi-Agent Distributed CBF & WebGPU Safety Polytope Studio | Decentralized reciprocal CBF responsibility sharing for `N`-vehicle swarms and WASM/WebGPU 3D safe-set visualizer. |
| `v1.0.0` Worst-Case Execution Proofs, Reachability Grid & Release | Bounded-iteration certificates, Hamilton-Jacobi offline viability verification harness, and stable 1.0 embedded C-ABI. |

## License

Licensed under the MIT License. See [LICENSE](LICENSE) for full terms.
