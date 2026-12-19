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

impl<const NX: usize, const NU: usize, const H: usize, const N: usize>
    crate::PredictionMap<NX, NU, H, N>
{
    /// Builds the affine state map for one model per transition.
    ///
    /// The horizon must fit in `H` and its scalar control count in `N`.
    pub fn new(
        initial: &ColVec<NX>,
        models: &[LinearModel<NX, NU>],
    ) -> Result<Self, crate::CondenseError> {
        use crate::{AffineState, CondenseError};

        let horizon = models.len();
        if horizon == 0 {
            return Err(PredictionError::EmptyHorizon.into());
        }
        let control_count = horizon
            .checked_mul(NU)
            .filter(|&count| count <= N && horizon <= H)
            .ok_or(CondenseError::CapacityExceeded)?;
        let mut state = AffineState {
            gain: aegis_linalg::Mat {
                data: [[0.0; N]; NX],
            },
            offset: *initial,
        };
        let mut states = [state; H];
        let zero = ColVec { data: [[0.0]; NU] };
        for (step, (model, output)) in models.iter().zip(&mut states).enumerate() {
            state.offset = model.step(&state.offset, &zero)?;
            state.gain = model
                .a
                .matmul(&state.gain)
                .map_err(|_| PredictionError::NonFinite)?;
            let start = step * NU;
            for (row, input) in state.gain.data.iter_mut().zip(&model.b.data) {
                row[start..start + NU].copy_from_slice(input);
            }
            *output = state;
        }
        Ok(Self {
            states,
            horizon,
            control_count,
        })
    }
}
