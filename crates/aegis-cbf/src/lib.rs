//! Fixed-size control barrier function primitives.
#![no_std]
#![forbid(unsafe_code)]

pub mod affine;
pub mod alpha;
pub mod ecbf;
pub mod first_crossing;
pub mod lie;
pub mod poles;
pub mod row_units;

pub mod slack;

pub mod correction;
pub mod fallback;

pub mod postcheck;
