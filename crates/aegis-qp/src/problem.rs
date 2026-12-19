use aegis_linalg::{AegisError, ColVec, Mat};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QpProblem<const N: usize, const M: usize> {
    pub h: Mat<N, N>,       // Symmetric positive-definite cost matrix H
    pub c: ColVec<N>,       // Linear objective vector c
    pub a: Mat<M, N>,       // Inequality constraint matrix A (A z <= b)
    pub b: ColVec<M>,       // Inequality upper-bound vector b
    pub active_rows: usize, // Runtime active row count (active_rows <= M)
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Checks row capacity and the finiteness of every stored coefficient.
    ///
    /// Returns a capacity error before checking coefficients.
    pub fn validate(&self) -> Result<(), AegisError> {
        if self.active_rows > M {
            return Err(AegisError::ActiveRowCapacityExceeded);
        }
        if !is_finite(&self.h) || !is_finite(&self.c) || !is_finite(&self.a) || !is_finite(&self.b)
        {
            return Err(AegisError::NonFiniteInput);
        }
        Ok(())
    }
}

pub(crate) fn is_finite<const R: usize, const C: usize>(matrix: &Mat<R, C>) -> bool {
    matrix.data.iter().flatten().all(|value| value.is_finite())
}
