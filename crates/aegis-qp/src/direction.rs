use crate::WarmStartError;
use aegis_linalg::{AegisError, ColVec};

/// Failure to compute an equality-constrained search direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectionError {
    /// The primal point or working set failed validation.
    InvalidWarmStart(WarmStartError),
    /// The Hessian could not be factored in strict mode.
    Hessian(AegisError),
    /// The active Schur complement could not be factored in strict mode.
    SchurComplement(AegisError),
    /// The solve or verification encountered invalid arithmetic or residuals.
    Solve(AegisError),
}

/// Direction and equality multipliers for a validated working set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchDirection<const N: usize, const M: usize> {
    /// Primal step tangent to the working set.
    pub step: ColVec<N>,
    /// Multipliers indexed by original constraint row, with zeros elsewhere.
    pub multipliers: ColVec<M>,
}
