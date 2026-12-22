# 0001 · Crate boundaries

Status: Accepted

## Context

The workspace serves embedded control code, C callers, and host analysis. Embedded callers need fixed-size data and a build that can run without the Rust standard library. Host tooling needs facilities such as JSON parsing and filesystem I/O.

## Decision

Keep matrix storage and factorization in `aegis-linalg`, generic quadratic programming in `aegis-qp`, and control-barrier assembly and fallback in `aegis-cbf`. Dependencies point toward the underlying math. Geometry, nominal control, and concrete envelopes have their own crates.

Keep C layout and raw-pointer validation in `aegis-ffi`. Keep scenario parsing and offline telemetry in `aegis-cli`, with visualization in `aegis-viz`. The workspace manifest and crate manifests describe the actual dependency edges.

## Consequences

The math crates can be exercised with fixed-size test data and reused by callers with different I/O needs. The C adapter owns layout and error translation. Changes to shared types or error semantics can require coordinated updates across crates.

## Design comparison

One crate with feature flags would make some internal changes easier to coordinate. It would also make host imports and C boundary code easier to introduce into build configurations used by embedded callers. Separate crate boundaries make those dependencies explicit at the cost of maintaining public interfaces between crates.

## Implementation and verification

- [Workspace membership](../../Cargo.toml), [QP dependencies](../../crates/aegis-qp/Cargo.toml), and [CBF dependencies](../../crates/aegis-cbf/Cargo.toml).
- [Matrix layout tests](../../crates/aegis-linalg/tests/layout.rs), [CBF fallback tests](../../crates/aegis-cbf/tests/fallback.rs), and [embedded target checks](../../.github/workflows/ci.yml).
