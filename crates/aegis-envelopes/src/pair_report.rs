//! Complementary pair margins after independent local decisions.

/// Failure to report complementary pair margins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairReportError {
    /// A body field, command, or configuration value is NaN or infinite.
    NonFiniteInput { id: u32 },
    /// The snapshot, decision set, or pair buffer is incomplete or oversized.
    CapacityExceeded,
    /// Radius, gain, timestep, bounds, or iteration cap is invalid.
    InvalidConfig,
    /// A snapshot body has no matching local decision.
    MissingDecision { id: u32 },
    /// A local decision is not accepted.
    InfeasibleDecision { id: u32 },
    /// Pair-share allocation failed.
    Share(crate::share::ShareError),
}

/// Classification of one complementary pair after independent decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairFlag {
    /// Both contributions are present and their sum matches the direct inequality.
    Consistent,
    /// One or both pair contributions are absent.
    Missing,
    /// The contributions are present but do not reconstruct the pair inequality.
    Inconsistent,
}
