//! Unit-norm barrier rows that remember their physical units.

use aegis_linalg::Mat;

/// Failure to normalize a row `a * u <= b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowError {
    /// A coefficient or the bound is NaN or infinite.
    NonFiniteInput,
    /// Every coefficient is zero, so the row has no direction.
    ZeroRow,
    /// The scale or the normalized bound overflows `f64`.
    Overflow,
}

/// The row `a * u <= b` with a control row of unit Euclidean norm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitRow<const N: usize> {
    /// Unit-norm control coefficients.
    pub a: Mat<1, N>,
    /// Upper bound divided by `scale`.
    pub b: f64,
    /// Euclidean norm of the original control row.
    pub scale: f64,
}
