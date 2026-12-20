use crate::support::finite_vec;
use aegis_linalg::{ColVec, Mat};

/// Failure to reduce a bounded Minkowski simplex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimplexError {
    /// A live simplex vertex is NaN or infinite.
    NonFiniteInput,
    /// The simplex has no live vertices.
    EmptySimplex,
    /// The live vertex count exceeds the four-slot capacity.
    CapacityExceeded,
    /// An intermediate or closest-feature coordinate left the finite range.
    NonFiniteResult,
}

/// Bounded Minkowski simplex with at most four vertices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Simplex {
    /// Candidate vertices in insertion order.
    pub points: [ColVec<3>; 4],
    /// Live vertex count. Valid values are 1 through 4.
    pub count: usize,
}

/// Closest feature of a simplex to the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosestFeature {
    /// Closest point on the reduced feature to the origin.
    pub point: ColVec<3>,
    /// Barycentric weights aligned with the original simplex vertices.
    pub weights: [f64; 4],
    /// Simplex reduced to the vertices that carry positive weight.
    pub reduced: Simplex,
}

fn require_simplex(simplex: &Simplex) -> Result<(), SimplexError> {
    if simplex.count == 0 {
        return Err(SimplexError::EmptySimplex);
    }
    if simplex.count > 4 {
        return Err(SimplexError::CapacityExceeded);
    }
    if simplex.points[..simplex.count]
        .iter()
        .any(|point| !finite_vec(point))
    {
        return Err(SimplexError::NonFiniteInput);
    }
    Ok(())
}

fn zero_vec() -> ColVec<3> {
    Mat {
        data: [[0.0], [0.0], [0.0]],
    }
}

fn checked_zip(
    left: &ColVec<3>,
    right: &ColVec<3>,
    op: fn(f64, f64) -> f64,
) -> Result<ColVec<3>, SimplexError> {
    let mut result = zero_vec();
    for (([value], [left_value]), [right_value]) in result
        .data
        .iter_mut()
        .zip(left.data.iter())
        .zip(right.data.iter())
    {
        *value = op(*left_value, *right_value);
        if !value.is_finite() {
            return Err(SimplexError::NonFiniteResult);
        }
    }
    Ok(result)
}

fn sub(left: &ColVec<3>, right: &ColVec<3>) -> Result<ColVec<3>, SimplexError> {
    checked_zip(left, right, |a, b| a - b)
}

fn add(left: &ColVec<3>, right: &ColVec<3>) -> Result<ColVec<3>, SimplexError> {
    checked_zip(left, right, |a, b| a + b)
}
