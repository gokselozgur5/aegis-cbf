#![no_std]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
#![forbid(unsafe_code)]

mod cholesky;
mod error;
mod ldlt;
mod matrix;

pub use cholesky::{cholesky, cholesky_solve_into, Cholesky, CholeskyError};
pub use error::AegisError;
pub use ldlt::{ldlt, ldlt_damped, BatchSolveError, Ldlt};
pub use matrix::{ColVec, Mat};
