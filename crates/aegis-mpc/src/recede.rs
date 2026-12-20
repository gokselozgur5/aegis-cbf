use aegis_linalg::ColVec;
use aegis_qp::{AdmmPrimal, AdmmSolveError};

use crate::{BoxBounds, CondenseError, LinearModel, PredictionError, TrackingTerm};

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

/// Last solver outcome retained by the controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecedingStatus {
    Idle,
    Solved { iterations: usize },
    Failed(RecedingError),
}

/// Open-loop controls retained after a successful solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecedingPlan<const NU: usize, const H: usize> {
    pub controls: [ColVec<NU>; H],
    pub first: ColVec<NU>,
    pub iterations: usize,
}

/// Bounded receding-horizon controller over a condensed linear model.
#[derive(Clone)]
pub struct RecedingHorizon<
    const NX: usize,
    const NU: usize,
    const H: usize,
    const N: usize,
    const M: usize,
> {
    models: [LinearModel<NX, NU>; H],
    state_terms: [TrackingTerm<NX>; H],
    input_terms: [TrackingTerm<NU>; H],
    terminal: TrackingTerm<NX>,
    state_bounds: [BoxBounds<NX>; H],
    input_bounds: [BoxBounds<NU>; H],
    horizon: usize,
    settings: RecedingSettings,
    primal: AdmmPrimal<N, M>,
    plan: Option<RecedingPlan<NU, H>>,
    status: RecedingStatus,
}

impl<const NX: usize, const NU: usize, const H: usize, const N: usize, const M: usize>
    RecedingHorizon<NX, NU, H, N, M>
{
    /// Last successful open-loop plan, if the latest update solved.
    pub fn plan(&self) -> Option<&RecedingPlan<NU, H>> {
        self.plan.as_ref()
    }

    /// Solver status from the latest update.
    pub fn status(&self) -> RecedingStatus {
        self.status
    }
}
