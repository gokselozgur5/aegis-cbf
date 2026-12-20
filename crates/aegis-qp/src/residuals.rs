use crate::{problem::is_finite, AdmmError, AdmmIterates, QpProblem};
use aegis_linalg::AegisError;

/// Infinity-norm primal and dual ADMM residuals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdmmResiduals {
    /// Maximum absolute consensus violation `A x - z`.
    pub primal: f64,
    /// Maximum absolute dual step `rho A^T (z - z_prev)`.
    pub dual: f64,
}

impl AdmmResiduals {
    /// True when both residuals are finite and at most `tolerance`.
    pub fn meets(&self, tolerance: f64) -> bool {
        self.primal.is_finite()
            && self.dual.is_finite()
            && self.primal <= tolerance
            && self.dual <= tolerance
    }
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Measures active-row primal and dual residuals between consecutive iterates.
    pub fn admm_residuals(
        &self,
        rho: f64,
        previous: &AdmmIterates<N, M>,
        current: &AdmmIterates<N, M>,
    ) -> Result<AdmmResiduals, AdmmError> {
        self.validate()?;
        if !(rho.is_finite() && rho > 0.0) {
            return Err(AdmmError::InvalidPenalty);
        }
        if !is_finite(&previous.x)
            || !is_finite(&previous.z)
            || !is_finite(&previous.u)
            || !is_finite(&current.x)
            || !is_finite(&current.z)
            || !is_finite(&current.u)
        {
            return Err(AegisError::NonFiniteInput.into());
        }
        let mut residuals = AdmmResiduals {
            primal: 0.0,
            dual: 0.0,
        };
        for (row, coefficients) in self.a.data[..self.active_rows].iter().enumerate() {
            let ax: f64 = coefficients
                .iter()
                .zip(current.x.data)
                .map(|(a, [x])| a * x)
                .sum();
            let primal = ax - current.z.data[row][0];
            if !primal.is_finite() {
                return Err(AegisError::NonFiniteInput.into());
            }
            residuals.primal = residuals.primal.max(primal.abs());
        }
        for column in 0..N {
            let mut dual = 0.0;
            for row in 0..self.active_rows {
                dual += self.a.data[row][column]
                    * (current.z.data[row][0] - previous.z.data[row][0]);
            }
            dual *= rho;
            if !dual.is_finite() {
                return Err(AegisError::NonFiniteInput.into());
            }
            residuals.dual = residuals.dual.max(dual.abs());
        }
        Ok(residuals)
    }
}
