//! Actuator box inequalities and fixed axis equalities.

use aegis_linalg::{ColVec, Mat};

/// Failure to construct actuator box constraints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxBoundsError {
    /// At least one limit on this axis is NaN or infinite.
    NonFiniteLimit { axis: usize },
    /// The lower limit exceeds the upper limit on this axis.
    InvertedLimits { axis: usize },
    /// The inequality storage cannot hold the pair for this axis.
    CapacityExceeded { axis: usize },
}

/// Constraints in the original actuator coordinates.
///
/// The leading `active_rows` of `a` and `b` encode `a * u <= b`.
/// Every populated entry in `fixed` also requires `u[axis] == value`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxBounds<const N: usize, const M: usize> {
    pub a: Mat<M, N>,
    pub b: ColVec<M>,
    pub active_rows: usize,
    pub fixed: [Option<f64>; N],
}

impl<const N: usize, const M: usize> BoxBounds<N, M> {
    /// Constructs actuator constraints from inclusive limits.
    ///
    /// Visits axes in index order. For each free axis, emits the lower row
    /// followed by the upper row. Fixed axes consume no inequality capacity.
    ///
    /// Returns the first invalid limit or insufficient row capacity encountered.
    pub fn new(lower: [f64; N], upper: [f64; N]) -> Result<Self, BoxBoundsError> {
        let mut bounds = Self {
            a: Mat {
                data: [[0.0; N]; M],
            },
            b: Mat {
                data: [[0.0; 1]; M],
            },
            active_rows: 0,
            fixed: [None; N],
        };
        for (axis, (lower, upper)) in lower.into_iter().zip(upper).enumerate() {
            validate_limits(axis, lower, upper)?;
            if lower == upper {
                bounds.fixed[axis] = Some(lower);
                continue;
            }

            let row = bounds.active_rows;
            if M - row < 2 {
                return Err(BoxBoundsError::CapacityExceeded { axis });
            }
            bounds.a.data[row][axis] = -1.0;
            bounds.b.data[row][0] = -lower;
            bounds.a.data[row + 1][axis] = 1.0;
            bounds.b.data[row + 1][0] = upper;
            bounds.active_rows += 2;
        }
        Ok(bounds)
    }
}

pub(crate) fn validate_limits(axis: usize, lower: f64, upper: f64) -> Result<(), BoxBoundsError> {
    if !lower.is_finite() || !upper.is_finite() {
        return Err(BoxBoundsError::NonFiniteLimit { axis });
    }
    if lower > upper {
        return Err(BoxBoundsError::InvertedLimits { axis });
    }
    Ok(())
}
