//! Bounded convex support mappings for three-dimensional primitives.

#![no_std]
#![forbid(unsafe_code)]

mod support;

pub use support::{ConvexShape, OrientedBox, Sphere, SupportError};
