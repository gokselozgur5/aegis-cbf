/// A working set seen again without a strictly lower objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CycleReport {
    /// Zero-based index of the record that closed the cycle.
    pub step: usize,
    /// Earliest retained visit of this set that `step` did not improve on.
    pub first_visit: usize,
}

/// A record the trace cannot accept. The trace is left unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleTraceError {
    /// The row index does not belong to an `M`-row problem.
    RowOutOfRange { row: usize },
}

/// The last `CAP` working sets of an `M`-row problem and their objectives.
#[derive(Clone, Copy, Debug)]
pub struct CycleTrace<const M: usize, const CAP: usize> {
    entries: [([bool; M], f64); CAP],
    len: usize,
    step: usize,
}

impl<const M: usize, const CAP: usize> CycleTrace<M, CAP> {
    /// Creates an empty trace.
    pub const fn new() -> Self {
        Self {
            entries: [([false; M], 0.0); CAP],
            len: 0,
            step: 0,
        }
    }
}

impl<const M: usize, const CAP: usize> Default for CycleTrace<M, CAP> {
    fn default() -> Self {
        Self::new()
    }
}
