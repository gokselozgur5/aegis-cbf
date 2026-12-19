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
