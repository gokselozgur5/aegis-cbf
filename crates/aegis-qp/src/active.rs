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
