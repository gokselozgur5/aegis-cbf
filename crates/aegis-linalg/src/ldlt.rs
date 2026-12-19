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
