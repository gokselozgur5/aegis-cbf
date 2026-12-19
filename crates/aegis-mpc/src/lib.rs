#![no_std]
#![forbid(unsafe_code)]

mod condense;
mod model;
mod prediction;

pub use condense::{AffineState, CondenseError, PredictionMap};
pub use model::{LinearModel, PredictionError};
pub use prediction::predict_states;
