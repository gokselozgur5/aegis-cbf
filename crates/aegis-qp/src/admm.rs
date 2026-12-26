use crate::{AdmmError, AdmmIterates, AdmmResiduals, QpProblem};
use aegis_linalg::{Ldlt, Mat};

/// Fixed-storage cache for the regularized ADMM primal factor.
#[derive(Clone, Default)]
pub struct AdmmPrimal<const N: usize, const M: usize> {
    entry: Option<(Coefficients<N, M>, Ldlt<N>)>,
    factorizations: usize,
}

#[derive(Clone, PartialEq)]
struct Coefficients<const N: usize, const M: usize> {
    h: Mat<N, N>,
    a: Mat<M, N>,
    active_rows: usize,
    rho: f64,
    sigma: f64,
}

impl<const N: usize, const M: usize> AdmmPrimal<N, M> {
    /// Number of successful factorizations, saturating; cache hits and failures do not count.
    pub fn factorizations(&self) -> usize {
        self.factorizations
    }

    /// Returns the factor for these coefficients, preserving the cache on failure.
    pub fn factor(
        &mut self,
        problem: &QpProblem<N, M>,
        rho: f64,
        sigma: f64,
    ) -> Result<&Ldlt<N>, AdmmError> {
        problem.validate()?;
        // The factor ignores padded rows, so they are zeroed in the key.
        let mut a = problem.a;
        a.data[problem.active_rows..].fill([0.0; N]);
        let key = Coefficients {
            h: problem.h,
            a,
            active_rows: problem.active_rows,
            rho,
            sigma,
        };
        let cache_hit = matches!(&self.entry, Some((cached, _)) if cached == &key);
        match (&mut self.entry, cache_hit) {
            (Some((_, factor)), true) => Ok(factor),
            (slot, _) => {
                let factor = problem.factor_admm_primal(rho, sigma)?;
                self.factorizations = self.factorizations.saturating_add(1);
                Ok(&slot.insert((key, factor)).1)
            }
        }
    }

    /// Returns the penalty to use after `residuals`, rescaling `u = y / rho`.
    ///
    /// The penalty doubles when the primal residual is at least ten times the
    /// dual one and halves in the mirrored case. The multiplier `y` is kept.
    /// Nothing changes if the new penalty would not be finite and positive.
    pub fn rescale_penalty(
        rho: f64,
        residuals: &AdmmResiduals,
        iterates: &mut AdmmIterates<N, M>,
    ) -> f64 {
        let AdmmResiduals { primal, dual } = *residuals;
        let updated = if primal > 0.0 && primal >= 10.0 * dual {
            rho * 2.0
        } else if dual > 0.0 && dual >= 10.0 * primal {
            rho * 0.5
        } else {
            return rho;
        };
        if !(updated.is_finite() && updated > 0.0) {
            return rho;
        }
        for [value] in &mut iterates.u.data {
            *value *= rho / updated;
        }
        updated
    }
}
