#![no_std]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
#![forbid(unsafe_code)]

mod active;
mod admm;
mod blockers;
mod constant_rows;
mod constraint_map;
mod cycle_trace;
mod direction;
mod equilibrate;
mod factor;
mod kkt;
mod phaseone;
mod primal;
mod problem;
mod projection;
mod release;
mod residuals;
mod resume;
mod solve;
mod split;
mod unconstrained;
mod warm;

pub use active::{ActiveSetError, ActiveSetSolution, ActiveSetStep, ActiveSetWorkspace};
pub use admm::AdmmPrimal;
pub use blockers::{BlockingStep, BlockingStepError};
pub use constant_rows::{ConstantRowError, RowClasses};
pub use constraint_map::{remap_multipliers, RemapError};
pub use cycle_trace::{CycleReport, CycleTrace, CycleTraceError};
pub use direction::{DirectionError, SearchDirection};
pub use equilibrate::Equilibrated;
pub use factor::AdmmError;
pub use kkt::KktResiduals;
pub use problem::QpProblem;
pub use projection::{AdmmBounds, AdmmStepError};
pub use release::ReleaseError;
pub use residuals::AdmmResiduals;
pub use resume::{AdmmResumeError, AdmmState};
pub use solve::{AdmmSolution, AdmmSolveError};
pub use split::AdmmIterates;
pub use warm::WarmStartError;
