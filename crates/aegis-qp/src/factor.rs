use crate::QpProblem;
use aegis_linalg::{ldlt, AegisError, Ldlt, Mat};

/// Failure to prepare or solve the ADMM primal system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmmError {
    InvalidPenalty,
    LinearAlgebra(AegisError),
}

impl From<AegisError> for AdmmError {
    fn from(error: AegisError) -> Self {
        Self::LinearAlgebra(error)
    }
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Factors `H + sigma I + rho A^T A` using the active rows of `A`.
    /// Both penalties must be finite and strictly positive.
    pub fn factor_admm_primal(&self, rho: f64, sigma: f64) -> Result<Ldlt<N>, AdmmError> {
        self.validate()?;
        validate_penalties(rho, sigma)?;
        for (row, entries) in self.h.data.iter().enumerate() {
            for (column, &value) in entries[..row].iter().enumerate() {
                if value != self.h.data[column][row] {
                    return Err(AegisError::NotPositiveDefinite.into());
                }
            }
        }
        let mut system = self.h;
        for (index, row) in system.data.iter_mut().enumerate() {
            row[index] += sigma;
        }
        for row in &self.a.data[..self.active_rows] {
            system = system.rank_one_update(
                rho,
                &Mat {
                    data: row.map(|value| [value]),
                },
            )?;
        }
        Ok(ldlt(&system)?)
    }
}

fn validate_penalties(rho: f64, sigma: f64) -> Result<(), AdmmError> {
    if rho.is_finite() && rho > 0.0 && sigma.is_finite() && sigma > 0.0 {
        Ok(())
    } else {
        Err(AdmmError::InvalidPenalty)
    }
}
