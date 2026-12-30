//! Decides for every frame whether a mower may go on or has to stop.
#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

pub mod braking;
mod frame;
mod guard;
mod machine;
mod motion;
pub mod track;

pub use frame::{Action, Approval, Flag, Frame, Reason, Sensed};
pub use guard::Guard;
pub use machine::Machine;
