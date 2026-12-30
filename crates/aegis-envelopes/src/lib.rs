//! Fixed-size safety envelopes for control inputs.

#![no_std]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
#![forbid(unsafe_code)]

pub mod box_map;
pub mod boxbounds;
pub mod compose;
pub mod cones;
pub mod local;
pub mod neighbor_age;
pub mod neighbor_delta;
pub mod neighbors;
pub mod origins;
pub mod pair_report;
pub mod planes;
pub mod poly_margin;
pub mod share;
pub mod slew;
