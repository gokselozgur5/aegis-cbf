#![no_std]
#![forbid(unsafe_code)]

mod model;
mod prediction;

pub use model::{LinearModel, PredictionError};
pub use prediction::predict_states;
