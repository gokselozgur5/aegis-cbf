use aegis_linalg::{ColVec, Mat};

/// Failure to evaluate a bounded support mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportError {
    /// A shape field or search direction is NaN or infinite.
    NonFiniteInput,
    /// The shape has no vertices or a negative extent.
    EmptyShape,
    /// The search direction is the zero vector.
    ZeroDirection,
    /// The live vertex count exceeds the fixed hull capacity.
    CapacityExceeded,
    /// An intermediate or support coordinate left the finite range.
    NonFiniteResult,
}

/// Convex body that returns one extreme point in a search direction.
pub trait ConvexShape {
    /// Returns a support point maximizing the inner product with `direction`.
    fn support(&self, direction: &ColVec<3>) -> Result<ColVec<3>, SupportError>;
}

pub(crate) fn finite_vec(vector: &ColVec<3>) -> bool {
    vector.data.iter().all(|[value]| value.is_finite())
}

pub(crate) fn require_direction(direction: &ColVec<3>) -> Result<(), SupportError> {
    if !finite_vec(direction) {
        return Err(SupportError::NonFiniteInput);
    }
    if direction.data.iter().all(|[value]| *value == 0.0) {
        return Err(SupportError::ZeroDirection);
    }
    Ok(())
}

pub(crate) fn dot(left: &ColVec<3>, right: &ColVec<3>) -> Result<f64, SupportError> {
    let mut sum = 0.0;
    for ([a], [b]) in left.data.iter().zip(right.data.iter()) {
        sum += a * b;
    }
    if sum.is_finite() {
        Ok(sum)
    } else {
        Err(SupportError::NonFiniteResult)
    }
}

pub(crate) fn column(matrix: &Mat<3, 3>, index: usize) -> ColVec<3> {
    Mat {
        data: [
            [matrix.data[0][index]],
            [matrix.data[1][index]],
            [matrix.data[2][index]],
        ],
    }
}
