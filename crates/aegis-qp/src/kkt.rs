use crate::{problem::is_finite, QpProblem};
use aegis_linalg::{AegisError, ColVec};

/// Residuals for a candidate solution to a quadratic program with inequalities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KktResiduals {
    /// Infinity norm of the Lagrangian gradient.
    pub stationarity: f64,
    /// Maximum positive inequality violation.
    pub primal_violation: f64,
    /// Smallest multiplier among populated rows, or zero when there are none.
    pub min_multiplier: f64,
    /// Maximum absolute product of a multiplier and its inequality residual.
    pub complementarity: f64,
}

impl KktResiduals {
    /// Checks the repository's stationarity, feasibility and complementarity tolerances.
    pub fn passes(&self) -> bool {
        let magnitude_range = 0.0..1e-7;
        magnitude_range.contains(&self.stationarity)
            && magnitude_range.contains(&self.primal_violation)
            && self.min_multiplier.is_finite()
            && self.min_multiplier >= -1e-9
            && magnitude_range.contains(&self.complementarity)
    }
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Evaluates KKT residuals over the populated constraint rows.
    pub fn kkt_residuals(
        &self,
        z: &ColVec<N>,
        lambda: &ColVec<M>,
    ) -> Result<KktResiduals, AegisError> {
        self.validate()?;
        if !is_finite(z) || !is_finite(lambda) {
            return Err(AegisError::NonFiniteInput);
        }
        const CAPACITY: AegisError = AegisError::ActiveRowCapacityExceeded;
        let a = self.a.data.get(..self.active_rows).ok_or(CAPACITY)?;
        let b = self.b.data.get(..self.active_rows).ok_or(CAPACITY)?;
        let lambda = lambda.data.get(..self.active_rows).ok_or(CAPACITY)?;
        let mut residuals = KktResiduals {
            stationarity: 0.0,
            primal_violation: 0.0,
            min_multiplier: lambda.first().map_or(0.0, |&[first]| first),
            complementarity: 0.0,
        };
        for (column, (row, &[linear])) in self.h.data.iter().zip(&self.c.data).enumerate() {
            let mut gradient = dot(row, z) + linear;
            for (constraint, &[dual]) in a.iter().zip(lambda) {
                gradient += constraint[column] * dual;
            }
            if !gradient.is_finite() {
                return Err(AegisError::NonFiniteInput);
            }
            residuals.stationarity = residuals.stationarity.max(gradient.abs());
        }
        for ((row, &[bound]), &[dual]) in a.iter().zip(b).zip(lambda) {
            let violation = dot(row, z) - bound;
            let product = dual * violation;
            if !violation.is_finite() || !product.is_finite() {
                return Err(AegisError::NonFiniteInput);
            }
            residuals.primal_violation = residuals.primal_violation.max(violation);
            residuals.min_multiplier = residuals.min_multiplier.min(dual);
            residuals.complementarity = residuals.complementarity.max(product.abs());
        }
        Ok(residuals)
    }
}
fn dot<const N: usize>(row: &[f64; N], z: &ColVec<N>) -> f64 {
    row.iter().zip(&z.data).map(|(&a, &[x])| a * x).sum()
}
