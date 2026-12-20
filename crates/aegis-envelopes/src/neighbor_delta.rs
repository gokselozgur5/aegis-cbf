//! Persistent neighbor slots that survive membership changes.

use crate::neighbors::{assemble, NeighborError, NeighborSample};

/// One occupied neighbor slot with its stored inequality dual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeighborRow {
    /// Sample currently occupying the slot.
    pub sample: NeighborSample,
    /// Nonnegative inequality dual for this row.
    pub multiplier: f64,
}

/// Failure to update a persistent neighbor table or write a dual.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeighborDeltaError {
    /// Sample checks reused from neighbor assembly.
    Neighbor(NeighborError),
    /// The requested slot is vacant or outside the table.
    EmptySlot { index: usize },
    /// The written multiplier is NaN or infinite.
    NonFiniteMultiplier { index: usize },
    /// The written multiplier is finite and negative.
    NegativeMultiplier { index: usize },
}

/// Fixed-capacity neighbor slots that keep identity across membership changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeighborTable<const N: usize> {
    slots: [Option<NeighborRow>; N],
}

impl<const N: usize> NeighborTable<N> {
    /// Returns the number of slots in the table.
    pub fn capacity(&self) -> usize {
        N
    }

    /// Returns the number of occupied slots.
    pub fn count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    /// Returns the occupied row at `index`, if that slot holds a sample.
    pub fn slot(&self, index: usize) -> Option<NeighborRow> {
        if index < N {
            self.slots[index]
        } else {
            None
        }
    }

    /// Returns the slot index of `id` when that identity is occupied.
    pub fn slot_of(&self, id: u32) -> Option<usize> {
        self.slots.iter().position(|slot| match slot {
            Some(row) => row.sample.id == id,
            None => false,
        })
    }

    /// Writes a finite nonnegative dual into an occupied slot.
    pub fn set_multiplier(&mut self, index: usize, value: f64) -> Result<(), NeighborDeltaError> {
        match self.slot(index) {
            Some(mut row) => {
                if !value.is_finite() {
                    return Err(NeighborDeltaError::NonFiniteMultiplier { index });
                }
                if value < 0.0 {
                    return Err(NeighborDeltaError::NegativeMultiplier { index });
                }
                row.multiplier = value;
                self.slots[index] = Some(row);
                Ok(())
            }
            None => Err(NeighborDeltaError::EmptySlot { index }),
        }
    }
}

/// Builds a persistent table from the first neighbor snapshot.
pub fn seed<const N: usize>(
    samples: &[NeighborSample],
) -> Result<NeighborTable<N>, NeighborDeltaError> {
    let set = assemble::<N>(samples).map_err(NeighborDeltaError::Neighbor)?;
    let mut table = NeighborTable { slots: [None; N] };
    for (index, slot) in table.slots.iter_mut().enumerate().take(set.count()) {
        if let Some(sample) = set.row(index) {
            *slot = Some(NeighborRow {
                sample,
                multiplier: 0.0,
            });
        }
    }
    Ok(table)
}

fn sample_with_id(samples: &[NeighborSample], id: u32) -> Option<NeighborSample> {
    samples.iter().copied().find(|sample| sample.id == id)
}

fn lowest_vacant<const N: usize>(table: &NeighborTable<N>) -> Option<usize> {
    table.slots.iter().position(Option::is_none)
}

/// Updates membership from a full next snapshot without moving remaining identities.
pub fn apply<const N: usize>(
    table: &mut NeighborTable<N>,
    samples: &[NeighborSample],
) -> Result<(), NeighborDeltaError> {
    assemble::<N>(samples).map_err(NeighborDeltaError::Neighbor)?;
    let mut next = *table;
    for slot in next.slots.iter_mut() {
        if let Some(row) = *slot {
            match sample_with_id(samples, row.sample.id) {
                Some(sample) => {
                    *slot = Some(NeighborRow {
                        sample,
                        multiplier: row.multiplier,
                    });
                }
                None => *slot = None,
            }
        }
    }
    for sample in samples {
        if next.slot_of(sample.id).is_none() {
            let slot = lowest_vacant(&next).ok_or(NeighborDeltaError::Neighbor(
                NeighborError::CapacityExceeded,
            ))?;
            next.slots[slot] = Some(NeighborRow {
                sample: *sample,
                multiplier: 0.0,
            });
        }
    }
    *table = next;
    Ok(())
}
