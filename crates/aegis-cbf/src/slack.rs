//! Quadratic slack for a single control Lyapunov inequality.

use aegis_linalg::{ColVec, Mat};

/// Coefficients of `0.5 * z^T H z + c^T z` subject to `A z <= b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QpCoefficients<const N: usize, const M: usize> {
    /// Quadratic objective matrix.
    pub h: Mat<N, N>,
    /// Linear objective vector.
    pub c: ColVec<N>,
    /// Inequality matrix.
    pub a: Mat<M, N>,
    /// Inequality upper bounds.
    pub b: ColVec<M>,
    /// Number of leading inequality rows in use.
    pub active_rows: usize,
}

/// A soft tracking inequality `a * u <= b` before relaxation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LyapunovRow<const N: usize> {
    /// Control coefficients.
    pub a: Mat<1, N>,
    /// Upper bound.
    pub b: f64,
}

/// Failure to augment a hard-constrained QP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlackError {
    /// The output needs one extra variable and room for both appended rows.
    InvalidDimensions,
    /// The weight is nonpositive or nonfinite.
    InvalidWeight,
    /// Doubling the weight overflowed the Hessian coefficient.
    PenaltyOverflow,
    /// At least one input coefficient is nonfinite.
    NonFiniteInput,
}
