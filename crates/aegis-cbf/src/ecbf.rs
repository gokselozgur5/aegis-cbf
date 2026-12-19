//! Exponential control barrier gains and inequalities.

use crate::poles::{expand_poles, PoleError};

/// A monic gain polynomial with strictly negative real poles.
///
/// The capacity includes the leading coefficient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExponentialGain<const CAPACITY: usize> {
    coefficients: [f64; CAPACITY],
    degree: usize,
}

/// Failure to construct an exponential barrier gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExponentialGainError {
    /// Exponential barriers require a relative degree of at least two.
    DegreeTooSmall,
    /// The pole polynomial could not be represented.
    Polynomial(PoleError),
}

impl<const CAPACITY: usize> ExponentialGain<CAPACITY> {
    /// Constructs the gain from one pole per derivative order.
    pub fn from_poles(poles: &[f64]) -> Result<Self, ExponentialGainError> {
        if poles.len() < 2 {
            return Err(ExponentialGainError::DegreeTooSmall);
        }
        let mut coefficients = [0.0; CAPACITY];
        expand_poles(poles, &mut coefficients).map_err(ExponentialGainError::Polynomial)?;
        Ok(Self {
            coefficients,
            degree: poles.len(),
        })
    }

    /// Returns the required relative degree.
    pub fn degree(&self) -> usize {
        self.degree
    }

    /// Returns coefficients in ascending order, including the leading one.
    pub fn coefficients(&self) -> &[f64] {
        &self.coefficients[..=self.degree]
    }
}

/// Failure to assemble an exponential barrier inequality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExponentialRowError {
    /// The derivative count differs from the gain degree.
    DegreeMismatch,
    /// A supplied derivative is nonfinite.
    NonFiniteDerivative,
    /// The weighted derivative sum is nonfinite.
    NonFiniteBound,
    /// An input derivative is nonzero before the final order.
    EarlyControl { order: usize },
    /// The final input derivative is identically zero.
    NoControlAuthority,
    /// Normalization overflowed or rounded a nonzero entry to zero.
    UnrepresentableRow,
}

impl<const CAPACITY: usize> ExponentialGain<CAPACITY> {
    /// Computes the control-independent term of the exponential inequality.
    ///
    /// The input lists (h) and its successive drift derivatives through
    /// degree minus one. The final drift derivative is supplied separately.
    pub fn drift_bound(
        &self,
        drift_chain: &[f64],
        final_drift: f64,
    ) -> Result<f64, ExponentialRowError> {
        use ExponentialRowError::*;

        if drift_chain.len() != self.degree {
            return Err(DegreeMismatch);
        }
        if !final_drift.is_finite() || drift_chain.iter().any(|value| !value.is_finite()) {
            return Err(NonFiniteDerivative);
        }
        let bound = drift_chain
            .iter()
            .zip(self.coefficients())
            .fold(final_drift, |sum, (value, gain)| sum + value * gain);
        if !bound.is_finite() {
            return Err(NonFiniteBound);
        }
        Ok(bound)
    }
}
