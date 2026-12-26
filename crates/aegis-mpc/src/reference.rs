use aegis_linalg::ColVec;

use crate::{predict_states, LinearModel, PredictionError};

/// Failure to evaluate errors against a reference path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceError {
    Prediction(PredictionError),
    ReferenceCountMismatch,
    NonFiniteReference,
}

/// Predicted state minus reference, for each stage and for the terminal target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReferenceErrors<const NX: usize, const CAPACITY: usize> {
    /// Entry zero belongs to the state after the first step. Unused entries are zero.
    pub stages: [ColVec<NX>; CAPACITY],
    /// Final predicted state minus the terminal reference.
    pub terminal: ColVec<NX>,
}

/// Predicts states as [`predict_states`] does and subtracts the references.
///
/// `references[k]` is compared with the state after step `k + 1`, so it must
/// have one entry per model. `terminal` is compared with the final state.
pub fn reference_errors<const NX: usize, const NU: usize, const CAPACITY: usize>(
    initial: &ColVec<NX>,
    models: &[LinearModel<NX, NU>],
    controls: &[ColVec<NU>],
    references: &[ColVec<NX>],
    terminal: &ColVec<NX>,
) -> Result<ReferenceErrors<NX, CAPACITY>, ReferenceError> {
    let mut stages = predict_states::<NX, NU, CAPACITY>(initial, models, controls)
        .map_err(ReferenceError::Prediction)?;
    if references.len() != models.len() {
        return Err(ReferenceError::ReferenceCountMismatch);
    }
    let mut values = references.iter().chain([terminal]).flat_map(|r| r.data);
    if !values.all(|[value]| value.is_finite()) {
        return Err(ReferenceError::NonFiniteReference);
    }
    let mut terminal_error = stages[models.len() - 1];
    subtract(&mut terminal_error, terminal)?;
    for (state, reference) in stages.iter_mut().zip(references) {
        subtract(state, reference)?;
    }
    Ok(ReferenceErrors {
        stages,
        terminal: terminal_error,
    })
}

fn subtract<const NX: usize>(
    state: &mut ColVec<NX>,
    reference: &ColVec<NX>,
) -> Result<(), ReferenceError> {
    for ([value], [target]) in state.data.iter_mut().zip(reference.data) {
        *value -= target;
        if !value.is_finite() {
            return Err(ReferenceError::Prediction(PredictionError::NonFinite));
        }
    }
    Ok(())
}
