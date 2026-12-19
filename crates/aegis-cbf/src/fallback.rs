//! Bounded control selection with a preconfigured braking action.

use aegis_linalg::ColVec;

/// Failure to configure a braking action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrakingConfigError {
    NonFinite { channel: usize },
    ReversedBounds { channel: usize },
    BrakingOutOfBounds { channel: usize },
}

/// Validated actuator bounds and a fixed braking action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrakingFilter<const N: usize> {
    lower: ColVec<N>,
    upper: ColVec<N>,
    braking: ColVec<N>,
}

impl<const N: usize> BrakingFilter<N> {
    /// Requires finite, ordered bounds and a finite braking value within each interval.
    pub fn new(
        lower: ColVec<N>,
        upper: ColVec<N>,
        braking: ColVec<N>,
    ) -> Result<Self, BrakingConfigError> {
        for channel in 0..N {
            let [min] = lower.data[channel];
            let [max] = upper.data[channel];
            let [value] = braking.data[channel];
            if !min.is_finite() || !max.is_finite() || !value.is_finite() {
                return Err(BrakingConfigError::NonFinite { channel });
            }
            if min > max {
                return Err(BrakingConfigError::ReversedBounds { channel });
            }
            if value < min || value > max {
                return Err(BrakingConfigError::BrakingOutOfBounds { channel });
            }
        }
        Ok(Self {
            lower,
            upper,
            braking,
        })
    }
}
