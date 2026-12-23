//! Exponential control barrier gains and inequalities.

use crate::lie::BarrierRow;
use crate::poles::{expand_poles, PoleError};
use aegis_linalg::Mat;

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

impl<const CAPACITY: usize> ExponentialGain<CAPACITY> {
    /// Builds the normalized inequality `a * u <= b` at one state.
    ///
    /// Use the same drift chain as in [Self::drift_bound]. Each corresponding
    /// control row is the derivative of that chain element along the input
    /// directions. All rows before the last must be exactly zero at this state.
    pub fn row<const M: usize>(
        &self,
        drift_chain: &[f64],
        final_drift: f64,
        control_chain: &[Mat<1, M>],
    ) -> Result<BarrierRow<M>, ExponentialRowError> {
        use ExponentialRowError::*;

        if control_chain.len() != self.degree {
            return Err(DegreeMismatch);
        }
        let bound = self.drift_bound(drift_chain, final_drift)?;
        for (index, row) in control_chain.iter().enumerate() {
            let [control] = row.data;
            if control.iter().any(|entry| !entry.is_finite()) {
                return Err(NonFiniteDerivative);
            }
            if index + 1 < self.degree && control.iter().any(|&entry| entry != 0.0) {
                return Err(EarlyControl { order: index + 1 });
            }
        }

        let [control] = control_chain[self.degree - 1].data;
        let scale = control.iter().map(|value| value.abs()).fold(0.0, f64::max);
        if scale == 0.0 {
            return Err(NoControlAuthority);
        }
        let a = control.map(|value| -value / scale);
        let b = bound / scale;
        let lost = |(scaled, original)| scaled == 0.0 && original != 0.0;
        if !b.is_finite() || lost((b, bound)) || a.into_iter().zip(control).any(lost) {
            return Err(UnrepresentableRow);
        }
        Ok(BarrierRow {
            a: Mat { data: [a] },
            b,
        })
    }
}

/// Failure to evaluate the ordered admissibility chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainMarginError {
    /// The poles cannot construct a gain at this capacity.
    Gain(ExponentialGainError),
    /// The derivative count differs from the pole count.
    DegreeMismatch,
    /// A supplied derivative is nonfinite.
    NonFiniteDerivative,
    /// An intermediate chain calculation is nonfinite.
    NonFiniteMargin,
}

/// Raw margins from the barrier through the last auxiliary condition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainMargins<const CAPACITY: usize> {
    values: [f64; CAPACITY],
    degree: usize,
    /// Zero-based index of the first strictly negative margin, if any.
    pub first_failed: Option<usize>,
}

impl<const CAPACITY: usize> ChainMargins<CAPACITY> {
    /// Returns all margins in evaluation order.
    pub fn values(&self) -> &[f64] {
        &self.values[..self.degree]
    }
}
