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

/// Original indices of the populated rows, split by classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowClasses<const M: usize> {
    retained: [usize; M],
    retained_count: usize,
    redundant: [usize; M],
    redundant_count: usize,
}

impl<const M: usize> RowClasses<M> {
    /// Nonconstant rows in their original order.
    pub fn retained(&self) -> &[usize] {
        &self.retained[..self.retained_count]
    }

    /// Satisfied all-zero rows in their original order.
    pub fn redundant(&self) -> &[usize] {
        &self.redundant[..self.redundant_count]
    }
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Classifies each populated row in one pass without changing the problem.
    ///
    /// An all-zero row is redundant when its bound is nonnegative, including
    /// negative zero. The first all-zero row with a negative bound is an error.
    pub fn classify_constant_rows(&self) -> Result<RowClasses<M>, ConstantRowError> {
        self.validate().map_err(ConstantRowError::Input)?;
        let mut classes = RowClasses {
            retained: [0; M],
            retained_count: 0,
            redundant: [0; M],
            redundant_count: 0,
        };
        let rows = self.a.data[..self.active_rows].iter().zip(&self.b.data);
        for (row, (coefficients, &[bound])) in rows.enumerate() {
            if coefficients.iter().any(|&a| a != 0.0) {
                classes.retained[classes.retained_count] = row;
                classes.retained_count += 1;
            } else if bound < 0.0 {
                return Err(ConstantRowError::Infeasible { row });
            } else {
                classes.redundant[classes.redundant_count] = row;
                classes.redundant_count += 1;
            }
        }
        Ok(classes)
    }
}
