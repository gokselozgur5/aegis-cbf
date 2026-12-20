//! Complementary pair margins after independent local decisions.

use crate::local::LocalConfig;

fn finite3(values: [f64; 3]) -> bool {
    values.iter().all(|value| value.is_finite())
}

fn validate_config(config: LocalConfig) -> Result<(), PairReportError> {
    if !config.radius.is_finite()
        || !config.alpha.is_finite()
        || !config.dt.is_finite()
        || !finite3(config.lower)
        || !finite3(config.upper)
    {
        return Err(PairReportError::InvalidConfig);
    }
    if config.radius < 0.0 || config.alpha <= 0.0 || config.dt <= 0.0 || config.max_iter == 0 {
        return Err(PairReportError::InvalidConfig);
    }
    if config
        .lower
        .iter()
        .zip(config.upper)
        .any(|(lower, upper)| *lower > upper)
    {
        return Err(PairReportError::InvalidConfig);
    }
    Ok(())
}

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

/// Complementary margins for one unordered pair on a shared snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairMargin {
    /// Lower simulated identity in the pair.
    pub i: u32,
    /// Higher simulated identity in the pair.
    pub j: u32,
    /// Body `i` contribution, absent when that input is missing.
    pub contribution_i: Option<f64>,
    /// Body `j` contribution, absent when that input is missing.
    pub contribution_j: Option<f64>,
    /// Direct pair inequality evaluated from both accepted commands.
    pub direct: f64,
    /// Missing, inconsistent, or consistent reconstruction.
    pub flag: PairFlag,
}

/// Fixed-capacity pair margins ordered by identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairReport<const P: usize> {
    pairs: [Option<PairMargin>; P],
    count: usize,
}

impl<const P: usize> PairReport<P> {
    /// Returns the number of stored pair margins.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns the pair stored at `index`, if that slot is occupied.
    pub fn pair(&self, index: usize) -> Option<PairMargin> {
        if index < self.count {
            self.pairs[index]
        } else {
            None
        }
    }
}
