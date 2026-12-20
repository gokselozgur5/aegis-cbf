//! Pairwise complementary responsibility shares.

/// Failure to allocate complementary pair shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareError {
    /// A weight is NaN or infinite.
    NonFiniteWeight,
    /// A weight is negative.
    NegativeWeight,
    /// Both weights are zero.
    ZeroTotal,
}

/// Complementary responsibility for one unordered pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairShare {
    /// Share assigned to the first body.
    pub gamma_ij: f64,
    /// Share assigned to the second body.
    pub gamma_ji: f64,
}
