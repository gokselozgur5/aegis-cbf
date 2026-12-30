//! Bounded convex support mappings and Minkowski simplex reduction.

#![no_std]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
#![forbid(unsafe_code)]

mod epa;
mod gjk;
mod polytope;
mod simplex;
mod sphere_query;
mod support;
mod witness;

pub use epa::{epa_penetration, EpaError, EpaOutcome, EpaStop};
pub use gjk::{gjk_distance, gjk_distance_bound, gjk_distance_with_touching, DistanceBound};
pub use gjk::{GjkCache, GjkError, GjkOutcome, GjkStop};
pub use polytope::{order_horizon, Face, Polytope, PolytopeError};
pub use simplex::{reduce_simplex, ClosestFeature, Simplex, SimplexError};
pub use sphere_query::sphere_distance;
pub use support::{ConvexShape, Hull, OrientedBox, Sphere, SupportError};
pub use witness::{minkowski_support, MinkowskiSupport, SupportWitness, SupportWitnessMap};
