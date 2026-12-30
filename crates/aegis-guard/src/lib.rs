//! Decides for every frame whether a mower may go on or has to stop.
#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod machine;

pub use machine::Machine;
