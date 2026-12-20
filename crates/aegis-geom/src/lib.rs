//! Bounded convex support mappings for three-dimensional primitives.

#![no_std]
#![forbid(unsafe_code)]

mod support;
mod witness;

pub use support::{ConvexShape, Hull, OrientedBox, Sphere, SupportError};
pub use witness::{MinkowskiSupport, SupportWitness, SupportWitnessMap};
