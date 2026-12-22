# Workspace Architecture and Interface Contracts

## Implemented workspace

The path dependencies below come from the crate manifests in the [Cargo workspace](../Cargo.toml). Each arrow points from a crate to its dependency. Dashed arrows mark test and example dependencies declared under `dev-dependencies`.

```mermaid
flowchart LR
    qp[aegis-qp] --> linalg[aegis-linalg]
    geom[aegis-geom] --> linalg
    cbf[aegis-cbf] --> linalg
    cbf --> qp
    mpc[aegis-mpc] --> linalg
    mpc --> qp
    envelopes[aegis-envelopes] --> linalg
    ffi[aegis-ffi] --> cbf
    ffi --> linalg
    ffi --> qp
    cli[aegis-cli] -.-> cbf
    cli -.-> linalg
    cli -.-> qp
    viz[aegis-viz]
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

## 3. Locked Const-Generic `#![no_std]` Contracts

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat<const R: usize, const C: usize> {
    pub data: [[f64; C]; R],
}
pub type ColVec<const N: usize> = Mat<N, 1>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QpProblem<const N: usize, const M: usize> {
    pub h: Mat<N, N>,       // Symmetric positive-definite cost matrix H
    pub c: ColVec<N>,       // Linear objective vector c
    pub a: Mat<M, N>,       // Inequality constraint matrix A (A z <= b)
    pub b: ColVec<M>,       // Inequality upper-bound vector b
    pub active_rows: usize, // Runtime active row count (active_rows <= M)
}

pub trait ControlAffineSystem<const NX: usize, const NU: usize> {
    fn drift(&self, x: &ColVec<NX>) -> ColVec<NX>;
    fn actuation(&self, x: &ColVec<NX>) -> Mat<NX, NU>;
}

pub trait BarrierConstraint<const NX: usize, const NU: usize> {
    fn evaluate(&self, x: &ColVec<NX>) -> f64;
    fn lie_row<S: ControlAffineSystem<NX, NU>>(&self, sys: &S, x: &ColVec<NX>) -> (Mat<1, NU>, f64);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldStatus {
    Optimal,
    SlackRelaxed,
    FallbackBraking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AegisError {
    NonFiniteInput,
    NotPositiveDefinite,
    ActiveRowCapacityExceeded,
    IterationLimitReached,
    PrimalInfeasible,
    KktResidualViolation,
}
```
