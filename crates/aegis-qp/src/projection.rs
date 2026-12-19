use aegis_linalg::ColVec;

use crate::AdmmError;

/// Bounds for the active rows of the ADMM split variable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdmmBounds<const M: usize> {
    pub lower: ColVec<M>,
    pub upper: ColVec<M>,
}

/// Failure to complete an ADMM iteration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmmStepError {
    Primal(AdmmError),
    InvalidBounds { row: usize },
    NonFiniteProjection { row: usize },
}

impl<const M: usize> AdmmBounds<M> {
    /// Projects one value and returns the residual from the projected value.
    pub(crate) fn project_row(
        &self,
        row: usize,
        shifted: f64,
    ) -> Result<(f64, f64), AdmmStepError> {
        let lower = self.lower.data[row][0];
        let upper = self.upper.data[row][0];
        if lower.is_nan()
            || upper.is_nan()
            || lower > upper
            || lower == f64::INFINITY
            || upper == f64::NEG_INFINITY
        {
            return Err(AdmmStepError::InvalidBounds { row });
        }
        let projected = shifted.clamp(lower, upper);
        let residual = shifted - projected;
        if !shifted.is_finite() || !residual.is_finite() {
            return Err(AdmmStepError::NonFiniteProjection { row });
        }
        Ok((projected, residual))
    }
}

impl From<AdmmError> for AdmmStepError {
    fn from(error: AdmmError) -> Self {
        Self::Primal(error)
    }
}
