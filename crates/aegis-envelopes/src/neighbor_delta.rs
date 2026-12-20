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
