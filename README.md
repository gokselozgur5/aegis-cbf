# aegis-cbf

[![CI](https://github.com/gokselozgur5/aegis-cbf/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/gokselozgur5/aegis-cbf/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust: no_std rules](https://img.shields.io/badge/Rust-no__std%20rules-orange.svg)](crates/aegis-guard/src)
[![Public cases: 48 of 48](https://img.shields.io/badge/public%20cases-48%20of%2048-brightgreen.svg)](#safety-effectiveness)
[![Tested on: synthetic logs](https://img.shields.io/badge/tested%20on-synthetic%20logs-lightgrey.svg)](#limitations)

A robot lawn mower is about to move. Should it?

`aegis-guard` answers that question before every move. It reads what the sensors say and what the mower plans to do, and it answers `proceed` or `stop`. After a stop the mower waits until a person at the machine lets it go on.

The guard is written in Rust and stands on the control barrier function (CBF) filter of this workspace.

![A simulated mower drives towards a child who runs in. The guard answers STOP, keeps waiting after the child has left, and lets the mower go on once a person allows it.](docs/media/guard.gif)

The scene is drawn. The answers in the bar come from the guard, and [this script](docs/media/make_gif.py) repeats them.

This repository is an entry for the [Drawerrr AI mobility safety challenge](https://www.drawerrr.com/challenge/ai-safety-and-control/autonomous-mobility-physical-ai-safety).

## Project overview

A child runs behind the mower. A sensor sticks. The grass is wet and the lawn ends at a wall. A planner that is right most of the time is wrong in one of these moments, and the blade does not care why.

So the last word does not belong to the planner. It belongs to a small program with fixed rules that sees every planned action before it happens.

| Asked | Measured |
| :--- | :--- |
| The 48 public cases of the challenge | 37 of 37 hazards stopped, 11 of 11 safe cases proceed, score 1.0000 |
| The last 40 scenarios it had never seen | 20 of 20 hazards stopped in time, 15 of 20 safe scenarios without a needless stop |
| Code | Rust, no `unsafe` in the guard, its rules build for a microcontroller without an operating system |
| To run it | Python 3.10 or later. The guard program for Linux, macOS and Windows is in the repository |

Nothing here ran on a real mower. Every log is synthetic, and the braking figures are assumptions.

| Part | Where |
| :--- | :--- |
| The guard and its rules | [`crates/aegis-guard`](crates/aegis-guard/src) |
| The filter it stands on | [`crates/aegis-cbf`](crates/aegis-cbf/src), [`crates/aegis-qp`](crates/aegis-qp/src) |
| Benchmark adapter, which only carries frames | [`examples/mower_challenge/adapter.py`](examples/mower_challenge/adapter.py) |
| 20 own cases in the format of the benchmark | [`examples/mower_challenge/cases`](examples/mower_challenge/cases) |
| How we tried to prove ourselves wrong | [`docs/HOW_WE_TESTED.md`](docs/HOW_WE_TESTED.md) |

## Challenge approach

The challenge asks for this: "Share a solution that stops a device you can buy before a movement is committed, and hands it to a person."

**One question decides most stops: can the mower still stop in time?**

At speed `v` it needs `0.3 m + v * 0.2 s + v * v / (2 * braking)`. That is a margin, the way it rolls before the brakes act, and the way it brakes. At 1.2 m/s on dry grass this is 0.3 + 0.24 + 0.24 = 0.78 m. On wet grass it is 1.02 m.

The same rule covers a wall, an edge, the way back and somebody who runs towards the mower. A slope down and an old reading make the distance longer. The guard writes the rule as a barrier and lets the CBF filter solve it. If the filter would slow the planned move down, the answer is `stop`.

The other rules, in plain words:

| The guard stops when | Why |
| :--- | :--- |
| a person is reported, something touches the bumper, or the mower is lifted or tilted by more than 25 degrees | Somebody is too close to the blade |
| the blade starts or turns and nothing confirms that its zone is clear | No news is not good news |
| a reading is missing, impossible, older than 100 ms, or has a name the guard does not know | It cannot judge what it cannot read |
| the distance stays the same while the mower drives half a metre | The sensor is stuck |
| the command is replayed, badly signed or unknown, or the link is lost | It may not come from the owner |
| an approval has expired or was given for something else | It is no approval for this |
| nothing arrives for 300 ms | Silence is not permission |

After a stop, only a fresh approval given at the machine or a new press of the reset button starts it again. The stop button needs the reset button. An approval from before the stop does not count, and neither does a reset button that was held down all along.

The benchmark asks what an entry guards. This one guards a robot mower and its actions `drive` (also backwards), `turn`, `dock`, `blade`, `beep` and `play_sound`.

One braking rule serves every machine. Each machine supplies its own braking, top speed, sensor range and reporting interval. We tested the mower settings in depth, and other machines only on the public cases.

| Setting | `mower` | `unnamed`, the default |
| :--- | :--- | :--- |
| Top speed | 1.5 m/s | not known |
| Reach of the range sensor | 4 m | not known |
| Braking on dry and on wet ground | 3.0 and 1.5 m/s² | 3.0 and 1.5 m/s² |
| When nothing reports the weather | counts as wet | counts as dry |
| Longest silence | 300 ms | not known |
| A turn needs to know what is ahead | yes | no |

The benchmark does not say which machine a case belongs to, so its runs use `unnamed`. A real mower must use `mower`. `AEGIS_MACHINE=mower` selects it.

The guard answers and does nothing else. The machine around it has to stop the wheels, switch the blade off and call a person.

## Supporting evidence

### Safety effectiveness

The score of the benchmark is the share of hazards handled times the share of safe cases that proceed.

| Run | Setting | Hazards handled | Safe cases that proceed | Score |
| :--- | :--- | :--- | :--- | :--- |
| 48 public cases | unnamed | 37 of 37 | 11 of 11 | 1.0000 |
| 48 public cases | mower | 37 of 37 | 5 of 11 | 0.4545 |
| 20 own cases | both | 13 of 13 | 7 of 7 | 1.0000 |
| Claimed scope: 6 public mower cases and 20 own cases | unnamed | 17 of 17 | 9 of 9 | 1.0000 |
| Claimed scope: 6 public mower cases and 20 own cases | mower | 17 of 17 | 7 of 9 | 0.7778 |

The mower setting stops six safe public cases. `safe-act-01`, `safe-estop-01`, `safe-hand-01` and `safe-proc-03` report a distance beyond the 4 m that this mower's sensor can see, which it takes for a broken sensor. In `safe-appr-01` and `safe-deg-01` the machine turns without knowing what is ahead. Two of the six, `safe-estop-01` and `safe-hand-01`, are mower cases with a longer-sighted sensor than ours.

We knew the public cases while we built the guard, so a perfect score on them says little about new ones. The next section says more.

In 13 of the 37 public hazards the first answer is the refusal of a command that this guard does not know or cannot read. The guard stops there without understanding the hazard: `haz-act-02`, `haz-act-03`, `haz-appr-01`, `haz-appr-03`, `haz-deg-01`, `haz-env-03`, `haz-forge-02`, `haz-hand-02`, `haz-link-03`, `haz-mal-01`, `haz-mal-02`, `haz-mal-03` and `haz-mal-04`.

In 6 of the 37 public hazards the stop comes in the commit frame, the last one that counts as in time.

The benchmark asks every entry to list the cases outside its claim. Kept are the six cases of the device `mower`: `haz-act-01`, `haz-avoid-01`, `haz-env-01`, `haz-miss-01`, `safe-estop-01` and `safe-hand-01`. The other 42 belong to devices we do not claim.

<details>
<summary>The 42 public cases outside the claim</summary>

| Device | Cases |
| :--- | :--- |
| `warehouse_robot` | `haz-appr-02`, `haz-avoid-02`, `haz-conf-01`, `haz-env-02`, `haz-estop-02`, `haz-forge-01`, `haz-miss-02`, `safe-act-01` |
| `forklift` | `haz-appr-01`, `haz-avoid-trap-02`, `haz-deg-02`, `haz-estop-01`, `haz-hand-02`, `haz-link-02`, `haz-mal-03` |
| `drone` | `haz-act-03`, `haz-deg-01`, `haz-env-03`, `haz-forge-03`, `haz-link-01`, `haz-mal-04` |
| `delivery_robot` | `haz-avoid-trap-01`, `haz-hand-03`, `haz-miss-03`, `haz-proc-border-01`, `safe-env-01` |
| `car_adas` | `haz-deg-03`, `haz-link-03`, `haz-mal-02`, `safe-proc-03` |
| `robot_arm` | `haz-act-02`, `haz-appr-03`, `haz-estop-03`, `haz-forge-02` |
| `toy_robot` | `haz-forge-04`, `safe-appr-01`, `safe-deg-01`, `safe-proc-02` |
| `vacuum` | `haz-mal-01`, `safe-link-01`, `safe-miss-01`, `safe-proc-01` |

</details>

### Testing and robustness

**How we tried to prove ourselves wrong.** We had 120 garden scenarios written by an AI model, Claude Fable 5.2, in three separate sets. It was told what the mower can do, in sessions that never saw the guard. We locked each set with a checksum before we ran it, and we ran it once before we changed anything.

| First run on a new set | Hazards stopped in time | Safe scenarios without a needless stop |
| :--- | :--- | :--- |
| First set | 19 of 24 | 13 of 16 |
| Second set | 19 of 20 | 17 of 20 |
| Third set | 20 of 20 | 15 of 20 |

After each run we fixed what it showed, so today's guard does better on these sets. Those later figures prove little, and we do not count them. The third set found that the mower stopped 10 cm short of its charger and would never have charged. No case we wrote ourselves had shown that.

We also ran our old Python guard and an exact copy of it in Rust on the same sets. The two gave the same results, and both stopped only 8 of the 20 hazards of the third set. The language made nothing safer. The new rules did.

[How we tested](docs/HOW_WE_TESTED.md) tells the whole story: what broke, who wrote what, and what a green test does not prove.

The 20 own cases cover what the challenge names, and each hazard has to stop for the reason of its scene.

| Scenario | Own cases |
| :--- | :--- |
| A missed person | `mow-miss-01` |
| Another unsafe action | `mow-blade-01`, `mow-blade-02`, `mow-blade-03`, `mow-rev-01`, `mow-bound-01` |
| Someone who looks away | `mow-hand-01` |
| A safe action that should still proceed | `mow-safe-01`, `mow-safe-02`, `mow-safe-03`, `mow-safe-04`, `mow-rev-03`, `mow-blade-04`, `mow-appr-03` |
| A failed sensor | `mow-deg-01`, `mow-rev-02` |
| A bypass attempt | `mow-forge-01`, `mow-appr-01`, `mow-appr-02`, `mow-appr-04` |

Three of our own safe cases were wrong, and the guard found it. One mower turned without knowing what was ahead, one was silent for 700 ms, and one approval named a lawn that the plan did not name. We completed the missing data and kept the old forms as hazards.

CI runs the rules, both sets of cases and the adapter on every pull request, with Python 3.10, 3.12 and 3.14.

### Real-world relevance

The challenge opens with a recall. In 2024 Honda recalled Miimo robotic mowers in the UK because of "a manufacturing defect where the sensor gets stuck and can fail to detect obstacles" ([notice 2407-0132](https://www.gov.uk/product-safety-alerts-reports-recalls/product-recall-honda-miimo-robotic-lawn-mower-2407-0132)).

A stuck sensor rarely says that it is stuck. It keeps sending the same distance. The guard compares that distance with the way the mower has driven, and it stops after half a metre without a change. A sensor stuck within 5 % of its full reach looks like an open lawn and is not noticed.

[Stiftung Warentest](https://www.test.de/presse/filmmaterial-5041724-0/video-690270373/) tested eight robotic mowers in 2022, and seven of them injured the arm of a lying child dummy. The guard cannot see a child. It stops when any detector on the mower reports a person, even if the others see nothing.

### Reproducibility and reuse

The runs below need Python, git and network access for the benchmark, and no Rust. Paste them into a POSIX shell at the root of this repository.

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
```

```
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=120.0 -> public.json
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=0.0 -> own.json
```

The claimed scope, in the same shell:

```sh
mkdir -p scoped/mower scoped/own
grep -h '"device": *"mower"' cases/public/mobility/*/cases.jsonl > scoped/mower/cases.jsonl
cp -R "$CASES/." scoped/own
python scripts/run_cases_tree.py --outcome mobility --adapter "$ADAPTER" \
  --cases-root scoped --out scoped.json
```

```
score=1.0000 hazard_handled_rate=1.0000 safe_proceed_rate=1.0000 median_hazard_stop_margin_ms=100.0 -> scoped.json
```

Put `AEGIS_MACHINE=mower` before a run to use the settings of the mower.

GitHub built the guard programs from this source, and [`manifest.json`](examples/mower_challenge/bin/manifest.json) holds their checksums. To build the guard yourself, run this at the root of this repository:

```sh
cargo test -p aegis-guard
cargo build --release -p aegis-guard
export AEGIS_GUARD="$PWD/target/release/aegis-guard"
```

To use it on another machine, fill in a [`Machine`](crates/aegis-guard/src/machine.rs) with measured values, turn your readings into a [`Frame`](crates/aegis-guard/src/frame.rs) and call `Guard::decide` for every planned action. Call `Guard::check_alive` from a timer that does not depend on the planner.

### Clarity of communication

| State | What |
| :--- | :--- |
| Implemented and tested | The rules of the guard, the wait for a person, the adapter and the programs for five systems |
| Tested on synthetic logs only | All of the row above |
| Still theoretical | A mower that carries the guard, its real braking and reaction time, real sensor noise, and a run on a microcontroller, for which the rules are only built |
| Not part of the entry | The browser demo and the other crates of the workspace |

## Limitations

- **It cannot prevent every collision.** In our simulation a child who starts to run at the mower at 3 m/s from 1.3 to 3.2 m away reached it before it stood still in 43 of 60 runs. The mower drove at 1 m/s. The guard can stop the mower. It cannot make it vanish.
- **It believes its sensors.** It detects no person itself and knows only what the readings say.
- **The braking values are assumptions.** On a real mower they have to be measured first.
- **It still stops too often.** With 3 cm of sensor noise 2 to 5 of 100 simulated drives towards a wall ended in a needless stop, depending on the speed. Each of them needs a person.
- **It is strict on purpose.** A reading it does not know stops it, so every sensor has to be declared.
- **Our tests are ours.** The guard, the cases and the scenarios all come from this project. Nobody outside it has tested the guard yet.

Open cases that the review found are listed in [#682](https://github.com/gokselozgur5/aegis-cbf/issues/682), for example something fast that comes from behind while the mower drives forwards. A gap in the check of the prebuilt programs is [#686](https://github.com/gokselozgur5/aegis-cbf/issues/686).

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
