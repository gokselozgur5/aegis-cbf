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
    /// A NaN objective cannot be compared, so it is not progress or a stall.
    NanObjective,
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

impl<const M: usize, const CAP: usize> CycleTrace<M, CAP> {
    /// Records one visit. Row order and repeated indices do not change a set.
    pub fn record(
        &mut self,
        rows: &[usize],
        objective: f64,
    ) -> Result<Option<CycleReport>, CycleTraceError> {
        if objective.is_nan() {
            return Err(CycleTraceError::NanObjective);
        }
        let mut set = [false; M];
        for &row in rows {
            *set.get_mut(row)
                .ok_or(CycleTraceError::RowOutOfRange { row })? = true;
        }
        let oldest = self.step - self.len;
        let report = self.entries[..self.len]
            .iter()
            .position(|&(seen, earlier)| seen == set && objective >= earlier)
            .map(|slot| CycleReport {
                step: self.step,
                first_visit: oldest + slot,
            });
        if let Some(last) = CAP.checked_sub(1) {
            if self.len == CAP {
                self.entries.rotate_left(1);
                self.len = last;
            }
            self.entries[self.len] = (set, objective);
            self.len += 1;
        }
        self.step = self.step.saturating_add(1);
        Ok(report)
    }
}

impl<const M: usize, const CAP: usize> CycleTrace<M, CAP> {
    /// Number of retained records, never more than `CAP`.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether no record is retained.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}
