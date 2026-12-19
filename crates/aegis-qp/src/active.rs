use crate::{BlockingStepError, DirectionError, KktResiduals, ReleaseError, WarmStartError};
use aegis_linalg::{AegisError, ColVec};

/// Failure to obtain a checked active-set solution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveSetError {
    IterationLimitReached,
    FeasibleStart(AegisError),
    Direction(DirectionError),
    BlockingStep(BlockingStepError),
    Release(ReleaseError),
    Certificate(AegisError),
    Step(WarmStartError),
}

/// A checked primal-dual solution with multipliers in original row order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveSetSolution<const N: usize, const M: usize> {
    pub primal: ColVec<N>,
    pub multipliers: ColVec<M>,
    pub residuals: KktResiduals,
}

/// An accepted transition in one active-set iteration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActiveSetStep {
    Advance {
        fraction: f64,
        blocker: Option<usize>,
    },
    Release {
        row: usize,
    },
}

impl<const N: usize, const M: usize> crate::QpProblem<N, M> {
    /// Solves with separate budgets for phase-one projections and search iterations.
    pub fn solve_active_set(
        &self,
        phase_one_budget: usize,
        max_iter: usize,
    ) -> Result<ActiveSetSolution<N, M>, ActiveSetError> {
        use ActiveSetError::*;
        if max_iter == 0 {
            return Err(IterationLimitReached);
        }
        let mut primal = self
            .feasible_start(phase_one_budget)
            .map_err(FeasibleStart)?;
        let mut rows = [0; M];
        let mut count = 0;
        for _ in 0..max_iter {
            let active = &rows[..count];
            let direction = self
                .search_direction(&primal, active, 1e-7, 1e-12)
                .map_err(Direction)?;
            let multipliers = direction.multipliers;
            let residuals = self
                .kkt_residuals(&primal, &multipliers)
                .map_err(Certificate)?;
            let solution = ActiveSetSolution {
                primal,
                multipliers,
                residuals,
            };
            if residuals.passes() {
                return Ok(solution);
            }
            let step = self
                .blocking_step_excluding(&primal, &direction.step, active)
                .map_err(BlockingStep)?;
            for ([value], [delta]) in primal.data.iter_mut().zip(direction.step.data) {
                *value += step.fraction * delta;
            }
            if let Some(row) = step.row {
                rows[count] = row;
                count += 1;
            }
        }
        Err(IterationLimitReached)
    }
}
