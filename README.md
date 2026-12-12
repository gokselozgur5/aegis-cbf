# aegis-cbf

Deterministic `#![no_std]` Rust Control Barrier Function (CBF) safety shield and fixed-capacity active-set Quadratic Programming (QP) solver specification for autonomous robotics.

> **Status:** Architectural & Mathematical Specification (`pre-v0.1.0`). Implementation crates are scheduled sequentially across the milestone roadmap below.

## Architectural Vision

Modern autonomous platforms increasingly pair classical autopilots with reinforcement-learning policies, vision-language-action planners, or high-level LLM decision loops.

Unverified nominal commands (`u_nom`) from stochastic or learned controllers can violate physical actuator limits, obstacle boundaries, or kinematic stability envelopes under distribution shift.

`aegis-cbf` is designed as a last-mile real-time mathematical safety filter placed directly ahead of hardware actuation.

At every high-rate control tick (100 Hz to 2 kHz), the shield projects `u_nom` onto the closest admissible control action `u*` that satisfies forward-invariance barrier inequalities on stack-allocated memory.

## Planned Workspace Crates

The planned workspace separates pure `#![no_std]` mathematical kernels from host verification tooling and foreign-function bindings.

| Crate | Environment | Planned Responsibility |
| :--- | :--- | :--- |
| `aegis-linalg` | `#![no_std]` | Const-generic fixed-size stack vectors/matrices, symmetric rank updates, and regularized `LDLT` factorization. |
| `aegis-qp` | `#![no_std]` | Bounded primal/dual active-set convex QP solver with compile-time state/constraint capacities and KKT diagnostics. |
| `aegis-cbf` | `#![no_std]` | Control-affine system traits, Lie derivative evaluators, first-order and high-order exponential CBFs, and slack relaxation. |
| `aegis-envelopes` | `#![no_std]` | Polyhedral 3D keep-in geofences, pairwise velocity-obstacle collision cones, and box/rate actuator constraints. |
| `aegis-ffi` | `#![no_std]` | Deterministic C-ABI wrapper with explicit error codes and panic-free boundary guards for C/C++ flight stacks. |
| `aegis-cli` | `std` | Closed-loop trajectory simulation harness, KKT residual verifier, and reproducible JSON/CSV benchmark runner. |

## Real-Time Safety Filter Pipeline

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

At each control tick, the shield solves a strictly convex, slack-relaxed Quadratic Program minimizing weighted actuator deviation from `u_nom`:

```text
min_{u, delta}   1/2 (u - u_nom)^T W (u - u_nom) + p delta^2
subject to       L_f h_i(x) + L_g h_i(x) u + alpha_i(h_i(x)) >= 0
                 L_f V_j(x) + L_g V_j(x) u + gamma_j(V_j(x)) + delta_j >= 0
                 u_min <= u <= u_max
```

Hard physical barriers (`h_i`) remain unrelaxed wherever feasible, whereas soft stability or secondary objectives (`V_j`) absorb transient conflict via high-penalty slack `delta` (`p >> 1`).

## Determinism & Safety Invariants

All core mathematical crates are specified against hard real-time embedded verification gates.

| Invariant | Target Specification | Verification Gate |
| :--- | :--- | :--- |
| Zero Heap Allocation | Strictly `#![no_std]` without `alloc`; all matrices and working sets use `const` generics on the stack. | Bare-metal `thumbv7em-none-eabihf` target check in CI. |
| Memory & Type Safety | `#![forbid(unsafe_code)]` enforced across `aegis-linalg`, `aegis-qp`, `aegis-cbf`, and `aegis-envelopes`. | Workspace-wide compiler lint denial (`-D warnings`). |
| Bounded Execution & Fallback | Hard active-set iteration cap (`MAX_ITER`) and non-finite input guard (`NaN` / `Inf`) triggering deterministic braking fallback `u_safe`. | Worst-case iteration bound tests and adversarial input checks. |
| KKT Optimality & Feasibility | Stationarity and primal feasibility KKT residuals `< 1e-7` (`f64`), alongside dual non-negativity and complementary slackness. | Closed-form KKT residual assertions across randomized QPs. |
| Ill-Conditioned Regularization | Positive diagonal Tikhonov damping (`eps >= 1e-9`) inside `LDLT` solves for collinear active barriers. | Degenerate multi-surface corner intersection test cases. |

## Milestone Roadmap

| Milestone | Planned Scope |
| :--- | :--- |
| `v0.1.0` Fixed-Size Linear Algebra & QP Core | Zero-alloc const-generic matrix primitives, regularized `LDLT` solver, and bounded active-set QP. |
| `v0.2.0` Control Barrier Function Primitives | Control-affine dynamics traits, first-order and high-order exponential CBFs, and CLF-CBF slack relaxation. |
| `v0.3.0` Robotics Safety Envelopes | Polyhedral 3D geofences, pairwise velocity-obstacle collision barriers, and actuator saturation constraints. |
| `v0.4.0` Embedded Verification & C-ABI | Cortex-M `no_std` target verification, deterministic fail-safe fallback policy, and C-ABI safety wrapper. |

## License

Licensed under the MIT License; see [LICENSE](LICENSE) for full terms.
