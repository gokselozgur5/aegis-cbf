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

| Crate | Runtime profile | Implemented responsibility |
| --- | --- | --- |
| [`aegis-linalg`](../crates/aegis-linalg/src/lib.rs) | `no_std` | Fixed-size matrices, column vectors, LDLT and Cholesky factorization. |
| [`aegis-qp`](../crates/aegis-qp/src/lib.rs) | `no_std` | Active-set and ADMM QP solvers, fixed-size problem storage and KKT diagnostics. |
| [`aegis-cbf`](../crates/aegis-cbf/src/lib.rs) | `no_std` | Control-affine and barrier APIs, Lie derivatives, exponential barriers, slack and fallback. |
| [`aegis-envelopes`](../crates/aegis-envelopes/src/lib.rs) | `no_std` | Polyhedral planes, cones, actuator and slew bounds, composition and neighbor-report handling. |
| [`aegis-geom`](../crates/aegis-geom/src/lib.rs) | `no_std` | Convex support mappings, support witnesses and closest-feature simplex reduction. |
| [`aegis-mpc`](../crates/aegis-mpc/src/lib.rs) | `no_std` | Linear prediction and condensed costs, finite-horizon LQR, iLQR and receding-horizon control. |
| [`aegis-ffi`](../crates/aegis-ffi/src/lib.rs) | `no_std`, C ABI | C-facing shield entry point, typed workspace, input validation and integer status mapping. |
| [`aegis-cli`](../crates/aegis-cli/src/lib.rs) | `std` | Host scenario, record and grid tools. |
| [`aegis-viz`](../crates/aegis-viz/src/lib.rs) | Host and WebAssembly | Convex volume clipping and plane slicing for the viewer. |

The mathematical layers have no dependency on I/O layers. Raw C pointers are handled at the FFI entry point.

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
