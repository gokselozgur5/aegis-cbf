//! Bounded convex support mappings for three-dimensional primitives.

#![no_std]
#![forbid(unsafe_code)]

mod support;
mod witness;

pub use support::{ConvexShape, Hull, OrientedBox, Sphere, SupportError};
pub use witness::{minkowski_support, MinkowskiSupport, SupportWitness, SupportWitnessMap};
