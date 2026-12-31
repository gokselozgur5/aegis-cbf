//! Decides for every frame whether a mower may go on or has to stop.
//!
//! A [`Guard`] is made for one [`Machine`] and is given one [`Frame`] of readings and the
//! planned [`Action`] at a time. It answers that the machine may go on, or the [`Reason`] to stop.
//! The rules need no allocation and no operating system. The `json` feature adds the
//! reader for the frames of the challenge benchmark.
#![cfg_attr(not(feature = "json"), no_std)]
#![forbid(unsafe_code)]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

pub mod braking;
mod frame;
mod guard;
#[cfg(feature = "json")]
pub mod json;
mod known;
mod machine;
mod motion;
mod slope;
mod track;
pub mod voice;

pub use frame::{Action, Approval, Flag, Frame, Kind, Reason, Sensed, Sensors};
pub use guard::Guard;
pub use machine::Machine;
