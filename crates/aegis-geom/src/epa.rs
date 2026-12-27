//! Penetration depth and normal by expanding a polytope inside `left - right`.

use crate::support::{dot, positive_sqrt};
use crate::{minkowski_support, Polytope, PolytopeError, SupportError, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};

/// Why an expansion ended without a depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpaStop {
    IterationLimit,
    Capacity,
    Stalled,
}

/// Result of a penetration query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EpaOutcome {
    /// Moving `right` by `depth * normal` leaves the shapes touching.
    Penetrating { depth: f64, normal: ColVec<3> },
    /// A negative support value proves the shapes are apart.
    Separated,
    /// The sampled support points span no tetrahedron.
    NoVolume,
    /// If the shapes overlap, `lower <= depth <= upper`, with `upper` along `normal`.
    Unresolved {
        stop: EpaStop,
        lower: f64,
        upper: f64,
        normal: ColVec<3>,
    },
}

/// Failure to evaluate a support mapping or to maintain the polytope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpaError {
    Support(SupportError),
    Polytope(PolytopeError),
}
