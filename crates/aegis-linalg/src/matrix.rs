use crate::AegisError;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat<const R: usize, const C: usize> {
    pub data: [[f64; C]; R],
}

pub type ColVec<const N: usize> = Mat<N, 1>;

impl<const R: usize, const C: usize> Mat<R, C> {
    fn is_finite(&self) -> bool {
        self.data.iter().flatten().all(|value| value.is_finite())
    }

    /// Transposes a finite matrix, swapping its row and column dimensions.
    pub fn transpose(&self) -> Result<Mat<C, R>, AegisError> {
        if !self.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        let mut data = [[0.0; R]; C];
        for (row, values) in self.data.iter().enumerate() {
            for (column, &value) in values.iter().enumerate() {
                data[column][row] = value;
            }
        }
        Ok(Mat { data })
    }

    /// Multiplies this matrix by a matrix with the matching inner dimension.
    ///
    /// Returns an error for non-finite operands or results.
    pub fn matmul<const K: usize>(&self, rhs: &Mat<C, K>) -> Result<Mat<R, K>, AegisError> {
        if !self.is_finite() || !rhs.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        let mut product = Mat {
            data: [[0.0; K]; R],
        };
        for (left, output) in self.data.iter().zip(&mut product.data) {
            for (&factor, right) in left.iter().zip(&rhs.data) {
                for (cell, &value) in output.iter_mut().zip(right) {
                    *cell += factor * value;
                }
            }
        }
        if !product.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        Ok(product)
    }
}

impl<const N: usize> Mat<N, N> {
    /// Returns this matrix plus `alpha * vector * vector.transpose()`.
    ///
    /// Updates each entry independently and rejects non-finite inputs or results.
    pub fn rank_one_update(&self, alpha: f64, vector: &ColVec<N>) -> Result<Self, AegisError> {
        if !alpha.is_finite() || !vector.is_finite() || !self.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        let mut updated = *self;
        for (row, values) in updated.data.iter_mut().enumerate() {
            for (column, cell) in values.iter_mut().enumerate() {
                // Keep the same multiplication order for mirrored entries.
                let left = vector.data[row.min(column)][0];
                let right = vector.data[row.max(column)][0];
                *cell += (alpha * left) * right;
            }
        }
        if !updated.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        Ok(updated)
    }
}
