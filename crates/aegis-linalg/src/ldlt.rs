use crate::{AegisError, ColVec, Mat};

/// Fixed-size factors of a symmetric positive-definite matrix after diagonal damping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ldlt<const N: usize> {
    lower: Mat<N, N>,
    diagonal: ColVec<N>,
    damping: f64,
}

impl<const N: usize> Ldlt<N> {
    /// Returns the unit lower triangular factor.
    pub fn lower(&self) -> &Mat<N, N> {
        &self.lower
    }

    /// Returns the entries of the diagonal factor.
    pub fn diagonal(&self) -> &ColVec<N> {
        &self.diagonal
    }

    /// Returns the shift requested on each diagonal entry, zero in strict mode.
    pub fn damping(&self) -> f64 {
        self.damping
    }
}

fn check_symmetric<const N: usize>(matrix: &Mat<N, N>) -> Result<(), AegisError> {
    if !matrix.data.iter().flatten().all(|value| value.is_finite()) {
        return Err(AegisError::NonFiniteInput);
    }

    for (row, values) in matrix.data.iter().enumerate() {
        for (column, &value) in values[..row].iter().enumerate() {
            if value != matrix.data[column][row] {
                return Err(AegisError::NotPositiveDefinite);
            }
        }
    }
    Ok(())
}

fn schur_entry(mut value: f64, left: &[f64], right: &[f64], diagonal: &[[f64; 1]]) -> f64 {
    for ((&left, &right), &[pivot]) in left.iter().zip(right).zip(diagonal) {
        value -= (left * pivot) * right;
    }
    value
}

fn fill_lower_row<const N: usize>(
    entries: &mut [f64; N],
    input: &[f64; N],
    previous: &[[f64; N]],
    diagonal: &ColVec<N>,
) -> Result<(), AegisError> {
    for (column, other) in previous.iter().enumerate() {
        let residual = schur_entry(input[column], &entries[..column], other, &diagonal.data);
        let value = residual / diagonal.data[column][0];
        if !value.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        entries[column] = value;
    }
    Ok(())
}
