//! Unit-norm barrier rows that remember their physical units.

use aegis_linalg::Mat;

/// Failure to normalize a row `a * u <= b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowError {
    /// A coefficient, bound or residual is NaN or infinite.
    NonFiniteInput,
    /// Every coefficient is zero, so the row has no direction.
    ZeroRow,
    /// The scale, normalized bound or converted residual overflows `f64`.
    Overflow,
    /// Scaling rounded a nonzero value to zero or the scale lost precision.
    PrecisionLoss,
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

impl<const N: usize> UnitRow<N> {
    /// Converts a residual of this row, such as `b - a * u`, to original units.
    pub fn original_residual(&self, normalized: f64) -> Result<f64, RowError> {
        if !normalized.is_finite() {
            return Err(RowError::NonFiniteInput);
        }
        let original = normalized * self.scale;
        if !original.is_finite() {
            return Err(RowError::Overflow);
        }
        if original == 0.0 && normalized != 0.0 {
            return Err(RowError::PrecisionLoss);
        }
        Ok(original)
    }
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
    let unit = ratios.map(|ratio| ratio / length);
    // A subnormal scale can be far from the true norm.
    let rounded = (scale / largest / length - 1.0).abs() > 4.0 * f64::EPSILON;
    let lost = |(scaled, original)| scaled == 0.0 && original != 0.0;
    if rounded || lost((bound, b)) || unit.into_iter().zip(row).any(lost) {
        return Err(RowError::PrecisionLoss);
    }
    Ok(UnitRow {
        a: Mat { data: [unit] },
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
