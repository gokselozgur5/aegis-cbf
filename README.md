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
