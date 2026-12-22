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
| [`aegis-viz`](../crates/aegis-viz/src/lib.rs) | Host and WebAssembly | Convex volume clipping and plane slicing for offline visualization. |

The mathematical layers have no dependency on I/O layers. Raw C pointers are handled at the FFI entry point.

## Implemented interface contracts

- [`Mat<R, C>` and `ColVec<N>`](../crates/aegis-linalg/src/matrix.rs) store fixed-size `f64` arrays. [`QpProblem<N, M>`](../crates/aegis-qp/src/problem.rs) stores cost and inequality coefficients with row capacity `M` and runtime count `active_rows`.
- [`ControlAffineSystem<N, M>` and `BarrierConstraint<N>`](../crates/aegis-cbf/src/affine.rs) provide drift and actuation, and barrier value and gradient, respectively. Checked evaluation validates state and callback outputs for finiteness. [Lie derivatives](../crates/aegis-cbf/src/lie.rs) are computed separately.
- [`AegisError`](../crates/aegis-linalg/src/error.rs), the [fallback interface](../crates/aegis-cbf/src/fallback.rs), and [`ShieldStatus`](../crates/aegis-ffi/src/status.rs) define the numerical, fallback and C ABI outcomes at their respective boundaries.

## Examples and planned work

The [offline mower challenge architecture](../examples/mower_challenge/ARCHITECTURE.md) documents the example's simulated device, commit-time guard, optional Rust solver and replay layers.

See the [architecture decision records](adr/README.md) for design decisions and the [roadmap](ROADMAP.md) for milestone targets, including penetration-depth queries, a WebGPU viewer and worst-case execution proofs.
