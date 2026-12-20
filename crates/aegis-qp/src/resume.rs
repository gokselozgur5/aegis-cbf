use crate::{AdmmError, AdmmIterates, AdmmResiduals, AdmmStepError};

/// Explicit ADMM continuation state for a bounded solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdmmState<const N: usize, const M: usize> {
    pub iterates: AdmmIterates<N, M>,
    pub residuals: AdmmResiduals,
    pub iterations: usize,
    pub active_rows: usize,
    pub rho: f64,
    pub sigma: f64,
}

impl<const N: usize, const M: usize> AdmmState<N, M> {
    /// Builds a cold state from initial iterates and the current scaling.
    pub fn cold(
        iterates: AdmmIterates<N, M>,
        active_rows: usize,
        rho: f64,
        sigma: f64,
    ) -> Self {
        Self {
            iterates,
            residuals: AdmmResiduals {
                primal: f64::INFINITY,
                dual: f64::INFINITY,
            },
            iterations: 0,
            active_rows,
            rho,
            sigma,
        }
    }
}

/// Failure to continue a bounded ADMM solve from explicit state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AdmmResumeError<const N: usize, const M: usize> {
    StaleState,
    InvalidTolerance,
    Step(AdmmStepError),
    Residual(AdmmError),
    IterationLimitReached { state: AdmmState<N, M> },
}

impl<const N: usize, const M: usize> From<AdmmStepError> for AdmmResumeError<N, M> {
    fn from(error: AdmmStepError) -> Self {
        Self::Step(error)
    }
}

impl<const N: usize, const M: usize> From<AdmmError> for AdmmResumeError<N, M> {
    fn from(error: AdmmError) -> Self {
        Self::Residual(error)
    }
}
