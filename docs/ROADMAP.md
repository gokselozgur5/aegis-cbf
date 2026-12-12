# Milestone Roadmap (`v0.1.0` to `v1.0.0`)

> **Status:** Active Roadmap (`pre-v0.1.0`). Each release milestone gates the next layer of the `#![no_std]` optimal-control and safety-filter stack.

## 1. Release Milestones & Quantitative Definition of Done

| Milestone | Crates Touched | Core Deliverables | Quantitative Definition of Done (DoD) |
| :--- | :--- | :--- | :--- |
| `v0.1.0` Fixed-Size Linear Algebra & QP Core | `aegis-linalg`, `aegis-qp` | Const-generic `Mat<R, C>`, symmetric rank updates, Tikhonov-damped `LDLT`, and bounded primal/dual active-set QP solver. | KKT stationarity/primal/complementarity residuals `< 1e-7` across 1,000+ seeded convex QPs; `thumbv7em-none-eabihf` compiles clean. |
| `v0.2.0` Control Barrier Function Primitives | `aegis-cbf` | `ControlAffineSystem` & `BarrierConstraint` traits, first-order CBF, high-order pole-placed ECBF, and CLF-CBF quadratic slack shield. | Zero hard-barrier violations (`h(x) >= -1e-5`) across 500-trial adversarial nominal-control RK4 simulations. |
| `v0.3.0` Robotics Safety Envelopes | `aegis-envelopes`, `aegis-cli` | 3D polyhedral keep-in geofences, pairwise velocity-obstacle cones, box/slew-rate actuator limits, and `aegis-cli` JSON/CSV runner. | Multi-constraint corner intersections converge or trigger `FallbackBraking` (`u_safe`) deterministically with zero panics. |
| `v0.4.0` Embedded Verification & C-ABI | `aegis-ffi` | Panic-free `#[repr(C)]` C-ABI safety shield wrapper, static header layout checks, and adversarial IEEE-754 `NaN`/`Inf` fault guards. | 100% C-ABI boundary test coverage, zero `alloc` symbols on bare-metal Cortex-M target, and deterministic status code mapping. |
| `v0.5.0` ADMM Solver, Linear MPC & LQR/iLQR Trajectory Tracking | `aegis-qp`, `aegis-mpc` | Operator-splitting ADMM QP backend, finite-horizon linear Model Predictive Control, and discrete-time Riccati LQR/iLQR trackers in `#![no_std]`. | ADMM primal/dual residuals match active-set optima within `1e-5`; MPC + CBF cascade respects state/input bounds on unstable plants. |
| `v0.6.0` no_std 3D Convex GJK/EPA Signed-Distance Collision Barriers | `aegis-geom`, `aegis-envelopes` | Allocation-free 3D support mappings, GJK separating distance, and bounded-polytope EPA penetration depth/normal gradients for convex CBFs. | GJK distances match analytic primitives `< 1e-7`; EPA contact normals match central finite-difference gradients `< 1e-5`. |
| `v0.7.0` Multi-Agent Distributed CBF & WebGPU Safety Polytope Studio | `aegis-envelopes`, `aegis-viz` | Decentralized reciprocal CBF responsibility sharing (`gamma_ij + gamma_ji = 1`) for `N`-agent swarms and WASM/WebGPU 3D polytope visualizer. | Collision-free 8-vehicle 3D antipodal swap without central QP coordination; `wasm32` WebGPU studio renders live active half-spaces. |
| `v1.0.0` Worst-Case Execution Proofs, Reachability Grid & Release | Workspace-wide | Bounded-iteration execution certificates, offline Hamilton-Jacobi control-viability grid verifier in `aegis-cli`, and frozen 1.0 C-ABI. | Zero open P0/P1 defects, verified viability volume against discrete HJ grid, and API/ABI stability freeze across all `#![no_std]` crates. |

## 2. Sequential Gate Policy

```mermaid
flowchart LR
    M1["v0.1.0 Linalg & Active-Set QP"] --> M2["v0.2.0 CBF / ECBF & Slack"]
    M2 --> M3["v0.3.0 Geofence & VO Envelopes"]
    M3 --> M4["v0.4.0 Cortex-M Gate & C-ABI"]
    M4 --> M5["v0.5.0 ADMM, MPC & LQR/iLQR"]
    M5 --> M6["v0.6.0 3D GJK/EPA Barriers"]
    M6 --> M7["v0.7.0 Swarm CBF & WebGPU Studio"]
    M7 --> M8["v1.0.0 HJ Viability & 1.0 Freeze"]
```

- **No Premature Crate Scaffolding:** Empty placeholder crates are prohibited; each crate enters the Cargo workspace only in its designated milestone with passing tests.
- **Release Sealing Rule:** A milestone tag is cut only when all milestone issues are closed, CI gates pass on host and `thumbv7em-none-eabihf`, and post-merge mathematical audits report zero unresolved P0/P1 findings.
