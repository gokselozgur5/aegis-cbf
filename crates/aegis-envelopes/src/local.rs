//! Independent reciprocal safety decisions on one shared snapshot.

/// Failure to evaluate or advance a local snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalError {
    /// A body field or configuration value is NaN or infinite.
    NonFiniteInput { id: u32 },
    /// Two bodies share the same simulated identity.
    DuplicateIdentity { id: u32 },
    /// The snapshot or a local constraint buffer is full.
    CapacityExceeded,
    /// Radius, gain, timestep, bounds, or iteration cap is invalid.
    InvalidConfig,
    /// The processing order is not a permutation of snapshot indices.
    InvalidOrder,
    /// Neighbor assembly failed.
    Neighbor(crate::neighbors::NeighborError),
    /// Pair-share allocation failed.
    Share(crate::share::ShareError),
    /// Constraint composition failed.
    Compose(crate::compose::ComposeError),
    /// A local decision cannot satisfy the reciprocal constraints.
    InfeasibleDecision { id: u32 },
}

/// One simulated body in a shared snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Stable simulated identity.
    pub id: u32,
    /// Position in the shared snapshot.
    pub position: [f64; 3],
    /// Nominal velocity used as the local command seed.
    pub velocity: [f64; 3],
    /// Nonnegative responsibility weight.
    pub weight: f64,
}
