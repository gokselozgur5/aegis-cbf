# Mathematical & Embedded Verification Matrix

> **Status:** Verification Specification (`pre-v0.1.0`). Defines the quantitative mathematical assertions and bare-metal compilation gates required for every crate before merge.

## 1. Mathematical Proof & Numerical Verification Matrix

Every convex optimization, barrier forward-invariance, and 3D signed-distance routine is verified against closed-form optimality conditions rather than heuristic visual inspection.

| Domain | Mathematical Property | Formal Assertion (`f64`) | Test Suite Strategy |
| :--- | :--- | :--- | :--- |
| KKT Stationarity | First-order Lagrangian gradient vanishes at primal-dual optimum `(z*, lambda*)`. | `\|\|H z* + c + A^T lambda*\|\|_inf < 1e-7` | Closed-form analytic QPs and 1,000+ seeded random SPD instances (`aegis-qp`). |
| KKT Primal Feasibility | Optimal control satisfies all linear half-space and box inequalities. | `max_i(0.0, (A z* - b)_i) < 1e-7` | Active boundary, vertex-intersection, and redundant half-space fixtures. |
| KKT Dual Feasibility | Lagrange multipliers on inequality rows remain non-negative. | `min_i(lambda_i*) >= -1e-9` | Multi-constraint active-set addition and deletion cycling tests. |
| KKT Complementarity | Inactive constraints carry zero dual weight; positive multipliers lie on active planes. | `max_i \|lambda_i* (A_i z* - b_i)\| < 1e-7` | Degenerate weakly active (`lambda_i* = 0`) corner test cases. |
| `LDLT` Conditioning | Rank-deficient active sets recover deterministic descent via diagonal Tikhonov damping. | `\|\|(K + eps I) d - r\|\|_inf < 1e-9` for `eps >= 1e-9` | Parallel and collinear duplicate barrier rows (`h_1 = h_2`). |
| Nagumo Invariance | Closed-loop trajectories initialized inside `C = {x : h(x) >= 0}` never cross `h(x) < -tol_dt`. | `min_t h(x(t)) >= -1e-5` under RK4 step `dt <= 1e-3` | 500-trial seeded Monte Carlo adversarial nominal-policy rollouts (`aegis-cbf`). |
| High-Order ECBF | Transverse Hurwitz pole placement bounds position barrier decay across relative degree `r >= 2`. | `L_f^r h(x) + L_g L_f^(r-1) h(x) u* + K_alpha eta_b(x) >= -1e-7` | Double-integrator and planar quadrotor braking-distance boundary tests. |
| GJK Signed Distance | Separating distance between disjoint convex polytopes matches dual support projection. | `\|d_gjk(A, B) - d_analytic(A, B)\| < 1e-7` | Sphere-box, capsule-hull, and grazing-face geometric pairs (`aegis-geom`). |
| EPA Contact Normal | Penetration normal aligns with central finite-difference gradient of signed distance `sd(x)`. | `\|\|n_epa(x) - grad_fd sd(x)\|\|_2 < 1e-5` (`h_fd = 1e-6`) | Shallow and deep convex polytope overlap perturbations across 3D axes. |
| Reciprocal Swarm CBF | Decentralized pairwise barrier shares sum to complete collision-avoidance margin. | `(L_g h_ij u_i*) + (L_g h_ji u_j*) + L_f h_ij + alpha(h_ij) >= -1e-7` | Symmetric head-on and 8-agent antipodal circle swap simulations. |

## 2. Adversarial & Fault-Injection Scenarios

1. **IEEE-754 Non-Finite Injection:** Inject `f64::NAN`, `f64::INFINITY`, and `f64::NEG_INFINITY` into every public struct field and assert `Err(AegisError::NonFiniteInput)` or `ShieldStatus::FallbackBraking` with zero panics.
2. **Conflicting Hard Half-Spaces:** Construct empty polytopes (`u >= 2` and `u <= -2`) and verify deterministic emission of `u_safe` clipped to `[u_min, u_max]`.
3. **Iteration Cap Exhaustion:** Run active-set and ADMM solvers with `max_iter = 1` on multi-constraint problems and assert bounded termination without unbounded looping.

## 3. Repro-First Defect Resolution Protocol

Every numerical, geometric, or safety-invariant defect follows an immutable two-commit verification sequence:

1. **Failing Reproduction Commit:** Isolate the minimal deterministic input (`Mat`, `QpProblem`, or state-action pair) that triggers the KKT violation, non-termination, or barrier breach in an automated unit test.
2. **Minimal Surgical Fix Commit:** Apply the smallest mathematically sound correction in a separate atomic commit so `git bisect` and reviewers can verify both failure sensitivity and resolution independently.

## 4. Embedded `#![no_std]` & Continuous Integration Gates

Every pull request targeting `main` must pass all five automated gates before merge:

| CI Stage | Command / Target | Pass Criterion |
| :--- | :--- | :--- |
| Formatting Gate | `cargo fmt --all -- --check` | Zero formatting diffs across workspace crates. |
| Strict Lint Gate | `cargo clippy --workspace --all-targets -- -D warnings` | Zero compiler or Clippy warnings; `#![forbid(unsafe_code)]` intact in core crates. |
| Host Mathematical Suite | `cargo test --workspace` | 100% pass across unit, KKT residual, GJK/EPA gradient, and Monte Carlo invariance tests. |
| Bare-Metal `no_std` Gate | `cargo check --target thumbv7em-none-eabihf -p aegis-linalg -p aegis-qp -p aegis-cbf -p aegis-envelopes -p aegis-ffi` | Zero `std` or `alloc` leakage on ARM Cortex-M4F/M7F FPU targets (extended to `aegis-mpc` and `aegis-geom` upon creation). |
| C-ABI Header & Layout Gate | `cargo test -p aegis-ffi` | `#[repr(C)]` struct size/alignment assertions and null-pointer boundary safety checks pass (`v0.4.0+`). |

## 5. Benchmark & Execution-Bound Telemetry (`v0.4.0`..`v1.0.0`)

- **Iteration Histograms:** `aegis-cli` exports worst-case and 99.9th-percentile active-set/ADMM iteration counts across randomized load profiles.
- **Zero-Allocation Proof:** Bare-metal link checks verify the absence of `#[global_allocator]` symbols in `#![no_std]` safety artifacts.
