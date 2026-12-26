use aegis_linalg::ColVec;

use crate::PredictionError;

/// Failure to evaluate errors against a reference path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceError {
    Prediction(PredictionError),
    ReferenceCountMismatch,
}

/// Predicted state minus reference, for each stage and for the terminal target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReferenceErrors<const NX: usize, const CAPACITY: usize> {
    /// Entry zero belongs to the state after the first step. Unused entries are zero.
    pub stages: [ColVec<NX>; CAPACITY],
    /// Final predicted state minus the terminal reference.
    pub terminal: ColVec<NX>,
}
