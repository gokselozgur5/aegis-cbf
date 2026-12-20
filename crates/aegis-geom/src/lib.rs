//! Bounded convex support mappings and Minkowski simplex reduction.

#![no_std]
#![forbid(unsafe_code)]

mod simplex;
mod support;
mod witness;

pub use simplex::{reduce_simplex, ClosestFeature, Simplex, SimplexError};
pub use support::{ConvexShape, Hull, OrientedBox, Sphere, SupportError};
pub use witness::{minkowski_support, MinkowskiSupport, SupportWitness, SupportWitnessMap};
