use aegis_linalg::{AegisError, ColVec, Mat};

use crate::{LinearModel, PredictionError, TrackingTerm};

/// Failure to evaluate or minimize a sparse horizon objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SparseError {
    Prediction(PredictionError),
    StageCountMismatch,
    NonSymmetricWeight,
    NonFinite,
    /// A linear algebra operation failed.
    Numerical(AegisError),
}

impl From<AegisError> for SparseError {
    fn from(error: AegisError) -> Self {
        Self::Numerical(error)
    }
}

impl From<PredictionError> for SparseError {
    fn from(error: PredictionError) -> Self {
        Self::Prediction(error)
    }
}

/// Computes `weight * (value - reference)`, rejecting asymmetric weights.
fn gradient<const D: usize>(
    term: &TrackingTerm<D>,
    value: &ColVec<D>,
) -> Result<ColVec<D>, SparseError> {
    if term.weight != term.weight.transpose()? {
        return Err(SparseError::NonSymmetricWeight);
    }
    let mut delta = *value;
    for ([entry], [target]) in delta.data.iter_mut().zip(term.reference.data) {
        *entry -= target;
    }
    Ok(term.weight.matmul(&delta)?)
}

fn penalty<const D: usize>(term: &TrackingTerm<D>, value: &ColVec<D>) -> Result<f64, SparseError> {
    let weighted = gradient(term, value).map_err(|error| match error {
        SparseError::Numerical(_) => SparseError::NonFinite,
        other => other,
    })?;
    let pairs = value
        .data
        .iter()
        .zip(term.reference.data)
        .zip(weighted.data);
    Ok(0.5 * pairs.map(|(([v], [r]), [w])| (v - r) * w).sum::<f64>())
}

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

    /// Tracking objective with the same terms as `PredictionMap::condense_cost`.
    ///
    /// Does not check that the states satisfy the stage equalities.
    pub fn objective(
        &self,
        states: &[ColVec<NX>],
        controls: &[ColVec<NU>],
        state_terms: &[TrackingTerm<NX>],
        input_terms: &[TrackingTerm<NU>],
        terminal: &TrackingTerm<NX>,
    ) -> Result<f64, SparseError> {
        let h = self.horizon;
        if [
            states.len(),
            controls.len(),
            state_terms.len(),
            input_terms.len(),
        ] != [h; 4]
        {
            return Err(SparseError::StageCountMismatch);
        }
        let mut total = penalty(terminal, &states[h - 1])?;
        for (term, state) in state_terms.iter().zip(states) {
            total += penalty(term, state)?;
        }
        for (term, control) in input_terms.iter().zip(controls) {
            total += penalty(term, control)?;
        }
        Some(total)
            .filter(|value| value.is_finite())
            .ok_or(SparseError::NonFinite)
    }
}
