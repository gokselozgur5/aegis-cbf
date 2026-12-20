use crate::{
    AdmmBounds, AdmmError, AdmmIterates, AdmmPrimal, AdmmResiduals, AdmmSolution, AdmmStepError,
    QpProblem,
};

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

    /// True when the stored row count or penalties no longer match.
    pub fn is_stale(&self, problem: &QpProblem<N, M>, rho: f64, sigma: f64) -> bool {
        self.active_rows != problem.active_rows || self.rho != rho || self.sigma != sigma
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

impl<const N: usize, const M: usize> AdmmPrimal<N, M> {
    /// Continues a bounded ADMM solve from explicit state.
    pub fn resume(
        &mut self,
        problem: &QpProblem<N, M>,
        bounds: &AdmmBounds<M>,
        (rho, sigma): (f64, f64),
        tolerance: f64,
        max_iter: usize,
        state: AdmmState<N, M>,
    ) -> Result<AdmmSolution<N, M>, AdmmResumeError<N, M>> {
        if state.is_stale(problem, rho, sigma) {
            return Err(AdmmResumeError::StaleState);
        }
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(AdmmResumeError::InvalidTolerance);
        }
        let mut staged = self.clone();
        let mut previous = state.iterates;
        let mut residuals = state.residuals;
        for step in 1..=max_iter {
            let current = staged.step_projected(problem, bounds, rho, sigma, &previous)?;
            residuals = problem.admm_residuals(rho, &previous, &current)?;
            previous = current;
            if residuals.meets(tolerance) {
                *self = staged;
                return Ok(AdmmSolution {
                    iterates: previous,
                    residuals,
                    iterations: state.iterations + step,
                });
            }
        }
        Err(AdmmResumeError::IterationLimitReached {
            state: AdmmState {
                iterates: previous,
                residuals,
                iterations: state.iterations.saturating_add(max_iter),
                active_rows: state.active_rows,
                rho,
                sigma,
            },
        })
    }
}
