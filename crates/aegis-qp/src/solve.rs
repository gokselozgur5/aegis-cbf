use crate::{AdmmError, AdmmIterates, AdmmResiduals, AdmmStepError};

/// A bounded ADMM run that met both residual tolerances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdmmSolution<const N: usize, const M: usize> {
    pub iterates: AdmmIterates<N, M>,
    pub residuals: AdmmResiduals,
    pub iterations: usize,
}

/// Failure to finish a bounded ADMM solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AdmmSolveError {
    InvalidTolerance,
    Step(AdmmStepError),
    Residual(AdmmError),
    IterationLimitReached { residuals: AdmmResiduals },
}

impl From<AdmmStepError> for AdmmSolveError {
    fn from(error: AdmmStepError) -> Self {
        Self::Step(error)
    }
}

impl From<AdmmError> for AdmmSolveError {
    fn from(error: AdmmError) -> Self {
        Self::Residual(error)
    }
}
