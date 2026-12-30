use crate::{QpProblem, WarmStartError};
use aegis_linalg::ColVec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseError {
    InvalidWarmStart(WarmStartError),
    InvalidDualTolerance,
    NonFiniteMultiplier { row: usize },
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Selects a row to release at a stationary point of the working set.
    /// Multipliers follow the original row indexing of [crate::SearchDirection].
    /// Among active multipliers strictly below `-dual_tolerance`, returns the
    /// lowest row index within `dual_tolerance` of the minimum, or `None` if none qualify.
    pub fn select_release_row(
        &self,
        primal: &ColVec<N>,
        active: &[usize],
        multipliers: &ColVec<M>,
        tightness_tolerance: f64,
        rank_tolerance: f64,
        dual_tolerance: f64,
    ) -> Result<Option<usize>, ReleaseError> {
        if !dual_tolerance.is_finite() || dual_tolerance < 0.0 {
            return Err(ReleaseError::InvalidDualTolerance);
        }
        self.validate_warm_start(primal, active, tightness_tolerance, rank_tolerance)
            .map_err(ReleaseError::InvalidWarmStart)?;
        let mut minimum = 0.0_f64;
        for &row in active {
            let outside = WarmStartError::RowOutOfRange { row };
            let outside = ReleaseError::InvalidWarmStart(outside);
            let &[value] = multipliers.data.get(row).ok_or(outside)?;
            if !value.is_finite() {
                return Err(ReleaseError::NonFiniteMultiplier { row });
            }
            minimum = minimum.min(value);
        }

        Ok(active
            .iter()
            .copied()
            .filter(|&row| {
                multipliers.data.get(row).is_some_and(|&[value]| {
                    value < -dual_tolerance && value - minimum <= dual_tolerance
                })
            })
            .min())
    }
}
