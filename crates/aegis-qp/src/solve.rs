use crate::{
    AdmmBounds, AdmmError, AdmmIterates, AdmmPrimal, AdmmResiduals, AdmmStepError, QpProblem,
};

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

impl<const N: usize, const M: usize> AdmmPrimal<N, M> {
    /// Iterates until both residuals meet `tolerance`, or `max_iter` is exhausted.
    ///
    /// Stops only when the primal and dual residuals are both at most `tolerance`.
    /// The cached factor is preserved unless a complete run returns.
    pub fn solve(
        &mut self,
        problem: &QpProblem<N, M>,
        bounds: &AdmmBounds<M>,
        rho: f64,
        sigma: f64,
        tolerance: f64,
        max_iter: usize,
        initial: AdmmIterates<N, M>,
    ) -> Result<AdmmSolution<N, M>, AdmmSolveError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(AdmmSolveError::InvalidTolerance);
        }
        let mut staged = self.clone();
        let mut previous = initial;
        let mut residuals = AdmmResiduals {
            primal: f64::INFINITY,
            dual: f64::INFINITY,
        };
        for iterations in 1..=max_iter {
            let current = staged.step_projected(problem, bounds, rho, sigma, &previous)?;
            residuals = problem.admm_residuals(rho, &previous, &current)?;
            previous = current;
            if residuals.meets(tolerance) {
                *self = staged;
                return Ok(AdmmSolution {
                    iterates: previous,
                    residuals,
                    iterations,
                });
            }
        }
        Err(AdmmSolveError::IterationLimitReached { residuals })
    }
}
