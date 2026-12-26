use aegis_linalg::{ColVec, Mat};

use crate::{LinearModel, PredictionError};

/// Stage equalities `x[k+1] - A[k] x[k] - B[k] u[k] = c[k]`, one block per step.
///
/// The fixed initial state is folded into the first right-hand side, so the
/// first stage has a zero `a` block and `offset = A[0] x0 + c[0]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SparseHorizon<const NX: usize, const NU: usize, const H: usize> {
    stages: [LinearModel<NX, NU>; H],
    horizon: usize,
}

impl<const NX: usize, const NU: usize, const H: usize> SparseHorizon<NX, NU, H> {
    /// Retains one block per transition. The horizon must be in `1..=H`.
    pub fn new(
        initial: &ColVec<NX>,
        models: &[LinearModel<NX, NU>],
    ) -> Result<Self, PredictionError> {
        let first = models.first().ok_or(PredictionError::EmptyHorizon)?;
        if models.len() > H {
            return Err(PredictionError::CapacityExceeded);
        }
        let mut stages = [*first; H];
        stages[..models.len()].copy_from_slice(models);
        stages[0].offset = first.step(initial, &ColVec { data: [[0.0]; NU] })?;
        stages[0].a = Mat {
            data: [[0.0; NX]; NX],
        };
        Ok(Self {
            stages,
            horizon: models.len(),
        })
    }

    /// Stage blocks in time order. Each `offset` is that stage's right-hand side.
    pub fn stages(&self) -> &[LinearModel<NX, NU>] {
        &self.stages[..self.horizon]
    }

    /// Equality residuals for successor states `x[1..]` and controls `u[0..]`.
    ///
    /// Unused output entries are zero.
    pub fn residuals(
        &self,
        states: &[ColVec<NX>],
        controls: &[ColVec<NU>],
    ) -> Result<[ColVec<NX>; H], PredictionError> {
        if states.len() != self.horizon || controls.len() != self.horizon {
            return Err(PredictionError::ControlCountMismatch);
        }
        let mut residuals = [ColVec { data: [[0.0]; NX] }; H];
        let mut previous = ColVec { data: [[0.0]; NX] };
        let pairs = states.iter().zip(controls);
        for ((stage, (state, control)), output) in
            self.stages().iter().zip(pairs).zip(&mut residuals)
        {
            let predicted = stage.step(&previous, control)?;
            for ((out, [x]), [p]) in output.data.iter_mut().zip(state.data).zip(predicted.data) {
                out[0] = x - p;
                if !out[0].is_finite() {
                    return Err(PredictionError::NonFinite);
                }
            }
            previous = *state;
        }
        Ok(residuals)
    }
}
