# Workspace Architecture & Interface Contracts

> **Status:** Architectural Blueprint (`pre-v0.1.0`). Defines the strict acyclic crate graph, module ownership rules, and const-generic `#![no_std]` type contracts.

## 1. Acyclic Crate Dependency DAG

```mermaid
flowchart TD
    Linalg["aegis-linalg (no_std fixed-size Mat/Vec & LDLT)"]
    QP["aegis-qp (no_std Active-Set & ADMM QP)"]
    Geom["aegis-geom (no_std 3D GJK/EPA Signed Distance)"]
    CBF["aegis-cbf (no_std Lie Derivatives, CBF/ECBF & Shield)"]
    MPC["aegis-mpc (no_std Linear MPC & LQR/iLQR)"]
    Env["aegis-envelopes (no_std Geofence, VO & Swarm Barriers)"]
    FFI["aegis-ffi (no_std C-ABI Safety Wrapper)"]
    CLI["aegis-cli (std Simulation, KKT & Viability Runner)"]
    Viz["aegis-viz (WASM/WebGPU 3D Safety Polytope Studio)"]

    Linalg --> QP
    Linalg --> Geom
    QP --> CBF
    QP --> MPC
    CBF --> Env
    Geom --> Env
    MPC --> Env
    Env --> FFI
    Env --> CLI
    Env --> Viz
```

## 2. Non-Overlapping Crate & Module Ownership Rules

| Crate | Runtime Profile | Exclusive Responsibility & Boundary Rules |
| :--- | :--- | :--- |
| `aegis-linalg` | `#![no_std]`, `#![forbid(unsafe_code)]` | Stack matrices, static dimensions, symmetric rank updates, and regularized `LDLT`; zero control-theory knowledge. |
| `aegis-qp` | `#![no_std]`, `#![forbid(unsafe_code)]` | Convex QP solvers (primal/dual active-set in `v0.1.0`, ADMM in `v0.5.0`) and KKT residual evaluators; independent of plant dynamics. |
| `aegis-cbf` | `#![no_std]`, `#![forbid(unsafe_code)]` | Control-affine dynamics traits, relative-degree Lie derivatives, class-`K_inf` schedules, slack-relaxed QP assembly, and fallback arbitration. |
| `aegis-geom` | `#![no_std]`, `#![forbid(unsafe_code)]` | Convex support mappings, simplex GJK distance queries, and bounded-polytope EPA contact normals (`v0.6.0`). |
| `aegis-mpc` | `#![no_std]`, `#![forbid(unsafe_code)]` | Finite-horizon state-input rollouts, Riccati LQR/iLQR backward passes, and nominal reference generation (`v0.5.0`). |
| `aegis-envelopes` | `#![no_std]`, `#![forbid(unsafe_code)]` | Concrete robotics barrier realizations: 3D polyhedral keep-in zones, velocity cones, GJK obstacle wrappers, and reciprocal swarm sharing. |
| `aegis-ffi` | `#![no_std]`, isolated `extern "C"` | Fixed-layout `#[repr(C)]` descriptors, null-pointer guards, and integer error mapping without unwinding across C boundaries. |
| `aegis-cli` | `std` host binary/library | Closed-loop ODE integrators, randomized Monte Carlo stress runners, CSV/JSON telemetry export, and Hamilton-Jacobi grid checks. |
| `aegis-viz` | `wasm32` / WebGPU | Interactive 3D visualization of half-space intersections, active barrier planes, and control-polytope projections (`v0.7.0`). |

- **No Reverse Edges:** Lower mathematical layers (`aegis-linalg`, `aegis-qp`, `aegis-geom`) shall never import higher robotics or I/O layers.
- **Single Unsafe Perimeter:** Only `aegis-ffi` may validate raw C pointers; all mathematical kernels pass typed Rust references and value arrays.
