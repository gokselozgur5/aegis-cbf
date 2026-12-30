use crate::{problem::is_finite, QpProblem};
use aegis_linalg::AegisError;
use aegis_linalg::ColVec;

/// Failure to select a feasible step fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockingStepError {
    InvalidProblem(AegisError),
    NonFinitePrimal,
    NonFiniteDirection,
    Infeasible { row: usize },
    NonFiniteArithmetic { row: usize },
}

/// Fraction of the proposed direction and the first constraint it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockingStep {
    /// Step length relative to the proposed direction, in `[0, 1]`.
    pub fraction: f64,
    /// Original constraint row index, if the step reaches an approaching face.
    pub row: Option<usize>,
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Finds the first populated inequality reached along `primal + fraction * direction`.
    /// An unobstructed step returns fraction one and no row. Ties retain the lowest row index.
    pub fn blocking_step(
        &self,
        primal: &ColVec<N>,
        direction: &ColVec<N>,
    ) -> Result<BlockingStep, BlockingStepError> {
        self.blocking_step_excluding(primal, direction, &[])
    }

    pub(crate) fn blocking_step_excluding(
        &self,
        primal: &ColVec<N>,
        direction: &ColVec<N>,
        active: &[usize],
    ) -> Result<BlockingStep, BlockingStepError> {
        use BlockingStepError::*;
        self.validate().map_err(InvalidProblem)?;
        if !is_finite(primal) {
            return Err(NonFinitePrimal);
        }
        if !is_finite(direction) {
            return Err(NonFiniteDirection);
        }
        let mut fraction = 1.0;
        let mut blocker = None;
        let rows = self.a.data.iter().zip(&self.b.data);
        for (row, (coefficients, &[bound])) in rows.enumerate().take(self.active_rows) {
            let dot = |vector: &ColVec<N>| -> f64 {
                let pairs = coefficients.iter().zip(&vector.data);
                pairs.map(|(&a, &[x])| a * x).sum()
            };
            let slack = bound - dot(primal);
            let slope = dot(direction);
            if !slack.is_finite() || !slope.is_finite() {
                return Err(NonFiniteArithmetic { row });
            }
            if slack < 0.0 {
                return Err(Infeasible { row });
            }
            if !active.contains(&row) && slope > 0.0 && slack <= slope {
                let candidate = slack.max(0.0) / slope;
                if blocker.is_none() || candidate < fraction {
                    fraction = candidate;
                    blocker = Some(row);
                }
            }
        }
        Ok(BlockingStep {
            fraction,
            row: blocker,
        })
    }
}
