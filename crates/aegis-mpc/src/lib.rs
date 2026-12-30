#![no_std]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
#![forbid(unsafe_code)]

mod bounds;
mod condense;
mod cost;
mod ilqr;
mod lqr;
mod model;
mod prediction;
mod recede;
mod reference;
mod riccati;
mod sparse;

pub use bounds::{BoxBounds, CondensedBounds};
pub use condense::{AffineState, CondenseError, PredictionMap};
pub use cost::{CondensedCost, TrackingTerm};
pub use ilqr::{
    iterative_lqr, DiscreteDynamics, IlqrError, IlqrLimits, IlqrSolution, IlqrStatus, QuadraticCost,
};
pub use lqr::{finite_horizon_lqr, finite_horizon_lqr_into, LqrError, LqrSolution, LqrStage};
pub use model::{LinearModel, PredictionError};
pub use prediction::predict_states;
pub use recede::{
    shift_controls, RecedingError, RecedingHorizon, RecedingPlan, RecedingSettings, RecedingStatus,
};
pub use reference::{reference_errors, ReferenceError, ReferenceErrors};
pub use sparse::{SparseError, SparseHorizon, SparseSolution};
