use aegis_linalg::{ColVec, Mat};

/// Failure to evaluate a state prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredictionError {
    ZeroDimension,
    EmptyHorizon,
    CapacityExceeded,
    ControlCountMismatch,
    NonFinite,
}

/// One discrete-time transition, defined by `x_next = A x + B u + offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearModel<const NX: usize, const NU: usize> {
    pub a: Mat<NX, NX>,
    pub b: Mat<NX, NU>,
    pub offset: ColVec<NX>,
}

impl<const NX: usize, const NU: usize> LinearModel<NX, NU> {
    /// Evaluates one transition. Rejects zero dimensions and nonfinite operands or results.
    pub fn step(
        &self,
        state: &ColVec<NX>,
        control: &ColVec<NU>,
    ) -> Result<ColVec<NX>, PredictionError> {
        if NX == 0 || NU == 0 {
            return Err(PredictionError::ZeroDimension);
        }
        let mut next = self
            .a
            .matmul(state)
            .map_err(|_| PredictionError::NonFinite)?;
        let input = self
            .b
            .matmul(control)
            .map_err(|_| PredictionError::NonFinite)?;
        for (([value], [input]), [offset]) in
            next.data.iter_mut().zip(input.data).zip(&self.offset.data)
        {
            *value = *value + input + offset;
            if !value.is_finite() {
                return Err(PredictionError::NonFinite);
            }
        }
        Ok(next)
    }
}
