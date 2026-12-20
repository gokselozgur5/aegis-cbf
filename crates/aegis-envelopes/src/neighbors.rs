//! Deterministic local neighbor constraints.

/// Failure to assemble a local neighbor buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeighborError {
    /// A position or velocity component is NaN or infinite.
    NonFiniteInput { id: u32 },
    /// Two samples share the same simulated identity.
    DuplicateIdentity { id: u32 },
    /// The input holds more neighbors than the fixed buffer.
    CapacityExceeded,
}

/// One simulated neighbor with a stable identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeighborSample {
    /// Stable simulated identity.
    pub id: u32,
    /// Position used by later local constraints.
    pub position: [f64; 3],
    /// Velocity used by later local constraints.
    pub velocity: [f64; 3],
}

/// Fixed-capacity neighbor rows ordered by identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeighborSet<const N: usize> {
    rows: [Option<NeighborSample>; N],
    count: usize,
}

impl<const N: usize> NeighborSet<N> {
    /// Returns the number of assembled neighbor rows.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns the neighbor stored at `index`, if that row is occupied.
    pub fn row(&self, index: usize) -> Option<NeighborSample> {
        if index < self.count {
            self.rows[index]
        } else {
            None
        }
    }
}

/// Copies samples into a fixed buffer ordered by simulated identity.
///
/// Insertion keeps equal identities adjacent so a later check can reject them.
pub fn assemble<const N: usize>(
    samples: &[NeighborSample],
) -> Result<NeighborSet<N>, NeighborError> {
    if samples.len() > N {
        return Err(NeighborError::CapacityExceeded);
    }
    for (index, sample) in samples.iter().enumerate() {
        if sample
            .position
            .iter()
            .chain(sample.velocity.iter())
            .any(|value| !value.is_finite())
        {
            return Err(NeighborError::NonFiniteInput { id: sample.id });
        }
        if samples[..index].iter().any(|other| other.id == sample.id) {
            return Err(NeighborError::DuplicateIdentity { id: sample.id });
        }
    }
    let mut set = NeighborSet {
        rows: [None; N],
        count: 0,
    };
    for sample in samples {
        let mut slot = set.count;
        while slot > 0 {
            match set.rows[slot - 1] {
                Some(previous) if previous.id > sample.id => {
                    set.rows[slot] = set.rows[slot - 1];
                    slot -= 1;
                }
                _ => break,
            }
        }
        set.rows[slot] = Some(*sample);
        set.count += 1;
    }
    Ok(set)
}
