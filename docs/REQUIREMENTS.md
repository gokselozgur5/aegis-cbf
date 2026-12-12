# Safety & Optimization Requirements Specification

> **Status:** Normative Specification (`pre-v0.1.0`). No solver crates are implemented yet; every requirement below defines an enforceable acceptance contract for upcoming milestones.

## 1. Functional Safety & Optimal Control Requirements

| ID | Category | Requirement Specification | Target Milestone |
| :--- | :--- | :--- | :--- |
| `REQ-001` | Linear Algebra | Fixed-size const-generic stack vector and matrix primitives (`Vec<N>`, `Mat<R, C>`) with symmetric rank-1 updates and Cholesky/`LDLT` solves. | `v0.1.0` |
| `REQ-002` | Active-Set QP | Strictly convex Quadratic Programming solver (`1/2 z^T H z + c^T z` subject to `A z <= b`) with compile-time variable and constraint capacities. | `v0.1.0` |
| `REQ-003` | First-Order CBF | Control-affine Lie derivative builder enforcing `L_f h(x) + L_g h(x) u + alpha(h(x)) >= 0` for extended class-`K_inf` functions. | `v0.2.0` |
| `REQ-004` | High-Order ECBF | Exponential CBF pole-placement builder for relative-degree `r >= 2` position barriers where first-order `L_g h(x) = 0`. | `v0.2.0` |
| `REQ-005` | CLF-CBF Slack | Quadratic slack relaxation on soft Control Lyapunov Function (CLF) stability constraints while preserving unrelaxed hard physical barriers. | `v0.2.0` |
| `REQ-006` | Safety Envelopes | Polyhedral 3D keep-in geofences, pairwise velocity-obstacle collision cones, and box/slew-rate actuator saturation constraints. | `v0.3.0` |
| `REQ-007` | Embedded C-ABI | Panic-free `#![no_std]` C foreign-function interface exposing opaque workspace structs and deterministic integer status codes. | `v0.4.0` |
| `REQ-008` | ADMM & MPC | Operator-splitting ADMM QP backend, condensed/sparse linear Model Predictive Control, and discrete-time LQR/iLQR reference trackers. | `v0.5.0` |
| `REQ-009` | 3D GJK/EPA | Allocation-free Gilbert-Johnson-Keerthi (GJK) and Expanding Polytope Algorithm (EPA) 3D signed distances and separating contact normals. | `v0.6.0` |
| `REQ-010` | Multi-Agent CBF | Decentralized reciprocal barrier responsibility weights (`gamma_ij + gamma_ji = 1`) for collision-free `N`-vehicle swarms without central coordination. | `v0.7.0` |
| `REQ-011` | Polytope Studio | WebAssembly and WebGPU 3D interactive viewer rendering feasible control polytopes, active barrier hyperplanes, and state trajectories. | `v0.7.0` |
| `REQ-012` | Viability Grid | Offline Hamilton-Jacobi reachability and discrete control-viability grid verifier auditing closed-loop safe sets under bounded actuation. | `v1.0.0` |

## 2. Explicit Non-Goals

- **Dynamic Heap Allocation in Core Kernels:** `aegis-linalg`, `aegis-qp`, `aegis-cbf`, `aegis-envelopes`, `aegis-mpc`, `aegis-geom`, and `aegis-ffi` shall never depend on `std` or `alloc`.
- **General Non-Convex NLP Solving:** Runtime embedded shields solve convex QPs or sequential quadratic subproblems (iLQR) with bounded iterations, never unbounded global non-convex searches.
- **Perception & SLAM Pipelines:** Raw point-cloud segmentation and state estimation remain upstream; `aegis-cbf` consumes bounded state estimates and convex obstacle primitives.
- **Hardware PWM/CAN Drivers:** The shield outputs verified control vectors `u*` or `u_safe` and never couples to vendor HAL peripheral registers.
