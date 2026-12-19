//! Collision-cone evaluation for synthetic constant-velocity point masses.

/// Invalid input or an unrepresentable result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConeError {
    /// A position, velocity, or radius input is NaN or infinite.
    NonFiniteInput,
    /// The combined radius is negative.
    NegativeRadius,
    /// An intermediate or output exceeded the supported floating-point range.
    Unrepresentable,
}

/// Degeneracy of the initial relative trajectory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConeStatus {
    /// The points are distinct and have nonzero relative velocity.
    Moving,
    /// The points are distinct and have zero relative velocity.
    Stationary,
    /// The points start at the same position, with any relative velocity.
    Coincident,
}

/// Closest approach over all nonnegative times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConeEvaluation {
    /// Initial trajectory status.
    pub status: ConeStatus,
    /// Earliest time attaining the minimum separation.
    pub time: f64,
    /// Squared separation at the closest approach.
    pub distance_squared: f64,
    /// Minimum squared separation minus squared combined radius.
    ///
    /// Positive means clearance, zero means contact, and negative means overlap.
    pub margin: f64,
}
