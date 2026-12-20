//! Timed neighbor samples classified against simulated time.

use crate::neighbors::NeighborSample;

/// One neighbor sample with a finite simulated timestamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedSample {
    /// Untimed neighbor geometry and identity.
    pub sample: NeighborSample,
    /// Finite simulated time in seconds.
    pub timestamp: f64,
}

/// Age class of one timed neighbor sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleAge {
    /// Timestamp is at most `max_age` behind `now`.
    Fresh,
    /// Timestamp is older than `max_age`.
    Expired,
    /// Timestamp is later than `now`.
    Future,
}

/// Whether every occupied row is a current measurement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proximity {
    /// Every occupied row is fresh, including an empty neighborhood.
    Known,
    /// At least one occupied row is expired or future.
    Unknown,
}
