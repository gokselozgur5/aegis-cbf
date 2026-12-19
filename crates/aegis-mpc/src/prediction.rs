use aegis_linalg::ColVec;

use crate::{LinearModel, PredictionError};

/// Predicts successive states for one model and control per time step.
///
/// The model slice determines the horizon and must have the same length as
/// the control slice. The horizon must be in `1..=CAPACITY`. Entry zero
/// contains the state after the first step. Unused entries are zero.
pub fn predict_states<const NX: usize, const NU: usize, const CAPACITY: usize>(
    initial: &ColVec<NX>,
    models: &[LinearModel<NX, NU>],
    controls: &[ColVec<NU>],
) -> Result<[ColVec<NX>; CAPACITY], PredictionError> {
    let horizon = models.len();
    if horizon == 0 {
        return Err(PredictionError::EmptyHorizon);
    }
    if horizon > CAPACITY {
        return Err(PredictionError::CapacityExceeded);
    }
    if horizon != controls.len() {
        return Err(PredictionError::ControlCountMismatch);
    }

    let mut states = [ColVec { data: [[0.0]; NX] }; CAPACITY];
    let mut state = *initial;
    for ((model, control), predicted) in models.iter().zip(controls).zip(&mut states) {
        state = model.step(&state, control)?;
        *predicted = state;
    }
    Ok(states)
}
