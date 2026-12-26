use crate::QpProblem;
use aegis_linalg::AegisError;

/// Failure to classify the constant inequalities of a problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstantRowError {
    Input(AegisError),
    /// An all-zero row has a negative bound. The index is the original row.
    Infeasible {
        row: usize,
    },
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Checks each populated row in one pass without changing the problem.
    ///
    /// An all-zero row with a nonnegative bound, including negative zero, is
    /// accepted. The first one with a negative bound is an error.
    pub fn classify_constant_rows(&self) -> Result<(), ConstantRowError> {
        self.validate().map_err(ConstantRowError::Input)?;
        let rows = self.a.data[..self.active_rows].iter().zip(&self.b.data);
        for (row, (coefficients, &[bound])) in rows.enumerate() {
            if bound < 0.0 && coefficients.iter().all(|&a| a == 0.0) {
                return Err(ConstantRowError::Infeasible { row });
            }
        }
        Ok(())
    }
}
