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
