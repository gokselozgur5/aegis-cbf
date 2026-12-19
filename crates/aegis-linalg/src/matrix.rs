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
}
