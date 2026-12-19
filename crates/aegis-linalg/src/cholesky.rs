use crate::{ldlt, AegisError, Mat};
/// Failure to factor or solve a strictly positive system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CholeskyError {
    /// The underlying input or arithmetic failed validation.
    Validation(AegisError),
}
/// Lower triangular Cholesky factor of a symmetric positive-definite matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cholesky<const N: usize> {
    lower: Mat<N, N>,
}
impl<const N: usize> Cholesky<N> {
    /// Returns the factor whose product with its transpose reconstructs the input.
    pub fn lower(&self) -> &Mat<N, N> {
        &self.lower
    }
}
/// Factors a finite symmetric matrix using the strict LDLT pivot checks.
pub fn cholesky<const N: usize>(matrix: &Mat<N, N>) -> Result<Cholesky<N>, CholeskyError> {
    let factors = ldlt(matrix).map_err(CholeskyError::Validation)?;
    let roots = factors.diagonal().data.map(|[pivot]| positive_sqrt(pivot));
    let mut lower = *factors.lower();
    for (row, entries) in lower.data.iter_mut().enumerate() {
        for (entry, root) in entries[..=row].iter_mut().zip(&roots) {
            *entry *= root;
            if !entry.is_finite() {
                return Err(CholeskyError::Validation(AegisError::NonFiniteInput));
            }
        }
    }
    Ok(Cholesky { lower })
}
// Scale subnormals into the normal range and use an exponent-based Newton seed.
fn positive_sqrt(value: f64) -> f64 {
    const SCALE: f64 = (1u64 << 54) as f64;
    let (scaled, correction) = if value < f64::MIN_POSITIVE {
        (value * SCALE, (1u64 << 27) as f64)
    } else {
        (value, 1.0)
    };
    let mut root = f64::from_bits((scaled.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..6 {
        root = 0.5 * (root + scaled / root);
    }
    root / correction
}
