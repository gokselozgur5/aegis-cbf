#![no_std]
#![forbid(unsafe_code)]

mod kkt;
mod problem;

pub use kkt::KktResiduals;
pub use problem::QpProblem;
