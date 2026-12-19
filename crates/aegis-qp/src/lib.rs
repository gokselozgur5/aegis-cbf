#![no_std]
#![forbid(unsafe_code)]

mod kkt;
mod problem;
mod unconstrained;
mod warm;

pub use kkt::KktResiduals;
pub use problem::QpProblem;
pub use warm::WarmStartError;
