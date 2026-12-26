//! Diagnostics for the difference between a nominal and an accepted control.

use crate::fallback::FallbackReason;
use aegis_linalg::ColVec;

/// Why the accepted control differs from the nominal control, if it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionReason {
    /// The checked solution equals the nominal control exactly.
    Unchanged,
    /// The checked solution differs from the nominal control, even by rounding.
    Projection,
    /// The braking action was selected, whatever its distance from nominal.
    Fallback(FallbackReason),
}

/// Record of one filter invocation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Correction<const N: usize> {
    pub nominal: ColVec<N>,
    pub accepted: ColVec<N>,
    /// Euclidean length of `nominal - accepted`.
    pub norm: f64,
    pub reason: CorrectionReason,
}
