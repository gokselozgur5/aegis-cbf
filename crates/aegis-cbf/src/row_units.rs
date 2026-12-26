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

/// Divides the row and its bound by the Euclidean norm of the row.
pub fn normalize_row<const N: usize>(a: &Mat<1, N>, b: f64) -> Result<UnitRow<N>, RowError> {
    let [row] = a.data;
    if !b.is_finite() || row.iter().any(|entry| !entry.is_finite()) {
        return Err(RowError::NonFiniteInput);
    }
    let largest = row.iter().fold(0.0, |max, entry| entry.abs().max(max));
    if largest == 0.0 {
        return Err(RowError::ZeroRow);
    }
    // Dividing by the largest entry first keeps the squares in range.
    let ratios = row.map(|entry| entry / largest);
    let length = root(ratios.iter().map(|ratio| ratio * ratio).sum());
    let scale = largest * length;
    let bound = b / scale;
    if !scale.is_finite() || !bound.is_finite() {
        return Err(RowError::Overflow);
    }
    Ok(UnitRow {
        a: Mat {
            data: [ratios.map(|ratio| ratio / length)],
        },
        b: bound,
        scale,
    })
}

// Newton iteration from an exponent-based seed; `value` lies in `1..=N`.
fn root(value: f64) -> f64 {
    let mut root = f64::from_bits((value.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..6 {
        root = 0.5 * (root + value / root);
    }
    root
}
