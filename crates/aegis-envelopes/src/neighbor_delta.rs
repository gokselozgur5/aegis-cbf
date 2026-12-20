//! Persistent neighbor slots that survive membership changes.

use crate::neighbors::{NeighborError, NeighborSample};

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
}
