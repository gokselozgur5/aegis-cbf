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

/// Allocates complementary shares from two finite nonnegative weights.
///
/// Scales by the larger weight so a finite pair cannot overflow the sum.
/// Endpoint pairs with one zero weight assign the full share to the other body.
pub fn allocate(weight_i: f64, weight_j: f64) -> Result<PairShare, ShareError> {
    if !weight_i.is_finite() || !weight_j.is_finite() {
        return Err(ShareError::NonFiniteWeight);
    }
    if weight_i < 0.0 || weight_j < 0.0 {
        return Err(ShareError::NegativeWeight);
    }
    let scale = weight_i.max(weight_j);
    if scale == 0.0 {
        return Err(ShareError::ZeroTotal);
    }
    let scaled_i = weight_i / scale;
    let scaled_j = weight_j / scale;
    let total = scaled_i + scaled_j;
    Ok(PairShare {
        gamma_ij: scaled_i / total,
        gamma_ji: scaled_j / total,
    })
}
