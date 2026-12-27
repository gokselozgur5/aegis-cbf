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

fn sub(left: &ColVec<3>, right: &ColVec<3>) -> ColVec<3> {
    let ([[a], [b], [c]], [[x], [y], [z]]) = (left.data, right.data);
    Mat {
        data: [[a - x], [b - y], [c - z]],
    }
}

fn cross(left: &ColVec<3>, right: &ColVec<3>) -> ColVec<3> {
    let ([[a], [b], [c]], [[x], [y], [z]]) = (left.data, right.data);
    Mat {
        data: [[b * z - c * y], [c * x - a * z], [a * y - b * x]],
    }
}

/// Sample with the largest score; the first one wins a tie.
fn best(
    samples: &[ColVec<3>; 14],
    score: impl Fn(&ColVec<3>) -> Result<f64, SupportError>,
) -> Result<ColVec<3>, EpaError> {
    let [mut chosen, ..] = *samples;
    let mut most = score(&chosen).map_err(EpaError::Support)?;
    for sample in samples {
        let value = score(sample).map_err(EpaError::Support)?;
        if value > most {
            (chosen, most) = (*sample, value);
        }
    }
    Ok(chosen)
}
