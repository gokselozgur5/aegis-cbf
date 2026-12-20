use aegis_qp::AdmmSolveError;

use crate::{CondenseError, PredictionError};

/// Bounded ADMM settings for one receding-horizon solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecedingSettings {
    pub rho: f64,
    pub sigma: f64,
    pub tolerance: f64,
    pub max_iter: usize,
}

/// Failure to advance the receding-horizon controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecedingError {
    ZeroDimension,
    EmptyHorizon,
    CapacityExceeded,
    StageCountMismatch,
    InvalidSettings,
    NonFinite,
    Condense(CondenseError),
    Prediction(PredictionError),
    Solver(AdmmSolveError),
    Infeasible { row: usize },
}

impl From<CondenseError> for RecedingError {
    fn from(error: CondenseError) -> Self {
        Self::Condense(error)
    }
}

impl From<PredictionError> for RecedingError {
    fn from(error: PredictionError) -> Self {
        Self::Prediction(error)
    }
}

impl From<AdmmSolveError> for RecedingError {
    fn from(error: AdmmSolveError) -> Self {
        Self::Solver(error)
    }
}
