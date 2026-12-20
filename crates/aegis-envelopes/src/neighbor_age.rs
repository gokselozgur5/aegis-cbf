//! Timed neighbor samples classified against simulated time.

use crate::neighbors::{assemble, NeighborError, NeighborSample};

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

/// One occupied neighborhood row with its timestamp and age class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgedNeighbor {
    /// Last supplied neighbor sample.
    pub sample: NeighborSample,
    /// Supplied simulated timestamp in seconds.
    pub timestamp: f64,
    /// Classification against the caller clock.
    pub age: SampleAge,
}

/// Failure to classify a timed neighbor snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeighborAgeError {
    /// Sample geometry, identity, or length failed neighbor checks.
    Neighbor(NeighborError),
    /// The caller clock is NaN or infinite.
    NonFiniteNow,
    /// The age window is NaN, infinite, or negative.
    InvalidMaxAge,
    /// A sample timestamp is NaN or infinite.
    NonFiniteTimestamp { id: u32 },
}

/// Fixed-capacity aged neighbor rows ordered by identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgeNeighborhood<const N: usize> {
    rows: [Option<AgedNeighbor>; N],
    count: usize,
}

impl<const N: usize> AgeNeighborhood<N> {
    /// Returns the fixed neighborhood capacity.
    pub fn capacity(&self) -> usize {
        N
    }

    /// Returns the number of occupied aged rows.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns the aged neighbor stored at `index`, if that row is occupied.
    pub fn row(&self, index: usize) -> Option<AgedNeighbor> {
        if index < self.count {
            self.rows[index]
        } else {
            None
        }
    }

    /// Returns unknown proximity when any occupied row is not fresh.
    pub fn proximity(&self) -> Proximity {
        if self
            .rows
            .iter()
            .take(self.count)
            .flatten()
            .any(|row| row.age != SampleAge::Fresh)
        {
            Proximity::Unknown
        } else {
            Proximity::Known
        }
    }

    /// Returns true only for an empty known neighborhood.
    pub fn clear_space(&self) -> bool {
        self.count == 0 && self.proximity() == Proximity::Known
    }
}

fn sample_is_finite(sample: NeighborSample) -> bool {
    sample
        .position
        .iter()
        .chain(sample.velocity.iter())
        .all(|value| value.is_finite())
}

fn classify(timestamp: f64, now: f64, max_age: f64) -> SampleAge {
    if timestamp > now {
        SampleAge::Future
    } else if !(now - timestamp).is_finite() || (now - timestamp) > max_age {
        SampleAge::Expired
    } else {
        SampleAge::Fresh
    }
}

fn timed_with_id(samples: &[TimedSample], id: u32) -> Option<TimedSample> {
    samples.iter().copied().find(|timed| timed.sample.id == id)
}

fn reject_track_inputs<const N: usize>(
    samples: &[TimedSample],
    now: f64,
    max_age: f64,
) -> Result<(), NeighborAgeError> {
    if !now.is_finite() {
        return Err(NeighborAgeError::NonFiniteNow);
    }
    if !max_age.is_finite() || max_age < 0.0 {
        return Err(NeighborAgeError::InvalidMaxAge);
    }
    if samples.len() > N {
        return Err(NeighborAgeError::Neighbor(NeighborError::CapacityExceeded));
    }
    for (index, timed) in samples.iter().enumerate() {
        if !sample_is_finite(timed.sample) {
            return Err(NeighborAgeError::Neighbor(NeighborError::NonFiniteInput {
                id: timed.sample.id,
            }));
        }
        if samples[..index]
            .iter()
            .any(|other| other.sample.id == timed.sample.id)
        {
            return Err(NeighborAgeError::Neighbor(
                NeighborError::DuplicateIdentity {
                    id: timed.sample.id,
                },
            ));
        }
        if !timed.timestamp.is_finite() {
            return Err(NeighborAgeError::NonFiniteTimestamp {
                id: timed.sample.id,
            });
        }
    }
    Ok(())
}

/// Classifies timed neighbor samples into a dense identity-ordered neighborhood.
pub fn track<const N: usize>(
    samples: &[TimedSample],
    now: f64,
    max_age: f64,
) -> Result<AgeNeighborhood<N>, NeighborAgeError> {
    reject_track_inputs::<N>(samples, now, max_age)?;
    let placeholder = NeighborSample {
        id: 0,
        position: [0.0; 3],
        velocity: [0.0; 3],
    };
    let mut untimed = [placeholder; N];
    for (slot, timed) in untimed.iter_mut().zip(samples.iter()) {
        *slot = timed.sample;
    }
    let set = assemble::<N>(&untimed[..samples.len()]).map_err(NeighborAgeError::Neighbor)?;
    let mut neighborhood = AgeNeighborhood {
        rows: [None; N],
        count: 0,
    };
    for dest in neighborhood.rows.iter_mut() {
        let Some(sample) = set.row(neighborhood.count) else {
            break;
        };
        let Some(timed) = timed_with_id(samples, sample.id) else {
            return Err(NeighborAgeError::Neighbor(NeighborError::CapacityExceeded));
        };
        *dest = Some(AgedNeighbor {
            sample,
            timestamp: timed.timestamp,
            age: classify(timed.timestamp, now, max_age),
        });
        neighborhood.count += 1;
    }
    Ok(neighborhood)
}
