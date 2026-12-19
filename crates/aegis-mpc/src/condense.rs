use aegis_linalg::{ColVec, Mat};

use crate::PredictionError;

/// Failure to construct a condensed horizon problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CondenseError {
    Prediction(PredictionError),
    CapacityExceeded,
    StageCountMismatch,
    NonFinite,
    NonSymmetricWeight,
    InvertedBounds,
}

impl From<PredictionError> for CondenseError {
    fn from(error: PredictionError) -> Self {
        Self::Prediction(error)
    }
}

/// One predicted state, expressed as `gain * controls + offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AffineState<const NX: usize, const N: usize> {
    pub gain: Mat<NX, N>,
    pub offset: ColVec<NX>,
}

/// Predicted states for time-ordered controls in a fixed-capacity vector.
#[derive(Clone, Debug, PartialEq)]
pub struct PredictionMap<const NX: usize, const NU: usize, const H: usize, const N: usize> {
    pub(crate) states: [AffineState<NX, N>; H],
    pub(crate) horizon: usize,
    pub(crate) control_count: usize,
}

impl<const NX: usize, const NU: usize, const H: usize, const N: usize> PredictionMap<NX, NU, H, N> {
    /// States after each transition, in time order.
    pub fn states(&self) -> &[AffineState<NX, N>] {
        &self.states[..self.horizon]
    }

    /// Number of scalar control variables. Remaining columns are zero.
    pub fn control_count(&self) -> usize {
        self.control_count
    }
}
