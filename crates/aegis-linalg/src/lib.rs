#![no_std]
#![forbid(unsafe_code)]

mod error;
mod matrix;

pub use error::AegisError;
pub use matrix::{ColVec, Mat};
