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
        let (row, _) = self.scaled_row(drift_chain, final_drift, control_chain)?;
        Ok(row)
    }

    /// Like [Self::row], also returning the positive divisor of the row.
    ///
    /// The divisor times a residual `b - a * u` of the row is that residual in
    /// the units of the unscaled inequality.
    pub fn scaled_row<const M: usize>(
        &self,
        drift_chain: &[f64],
        final_drift: f64,
        control_chain: &[Mat<1, M>],
    ) -> Result<(BarrierRow<M>, f64), ExponentialRowError> {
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
        let a = Mat { data: [a] };
        Ok((BarrierRow { a, b }, scale))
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
    /// The sign at this zero-based order cannot be certified.
    IndeterminateMargin { order: usize },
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
    /// Returns the rounded margins in evaluation order.
    pub fn values(&self) -> &[f64] {
        &self.values[..self.degree]
    }
}

/// Evaluates each auxiliary condition by applying the next pole in caller order.
///
/// Supply the barrier and its drift derivatives through degree minus one.
/// Each auxiliary condition applies `D - pole` to the preceding condition,
/// where `D` is the drift derivative. The first failure is certified for the
/// real values represented by the inputs. An unresolved sign before any
/// certified failure returns [ChainMarginError::IndeterminateMargin].
pub fn chain_margins<const CAPACITY: usize>(
    poles: &[f64],
    drift_chain: &[f64],
) -> Result<ChainMargins<CAPACITY>, ChainMarginError> {
    use ChainMarginError::*;
    let degree = ExponentialGain::<CAPACITY>::from_poles(poles)
        .map_err(Gain)?
        .degree();
    if drift_chain.len() != degree {
        return Err(DegreeMismatch);
    }
    if drift_chain.iter().any(|value| !value.is_finite()) {
        return Err(NonFiniteDerivative);
    }
    let mut values = [0.0; CAPACITY];
    values[..degree].copy_from_slice(drift_chain);
    let mut bounds = [(0.0, 0.0); CAPACITY];
    for (bound, &value) in bounds.iter_mut().zip(drift_chain) {
        *bound = (value, -value);
    }
    for (order, &pole) in poles[..degree - 1].iter().enumerate() {
        // Descend so each update still sees the previous order's derivative.
        for index in ((order + 1)..degree).rev() {
            values[index] -= pole * values[index - 1];
            if !values[index].is_finite() {
                return Err(NonFiniteMargin);
            }
            // Store the lower bound and the lower bound on the negated margin.
            let (lower, negated_upper) = bounds[index];
            let (derivative_lower, negated_derivative_upper) = bounds[index - 1];
            bounds[index] = (
                margin_bounds::lower_bound(lower, -pole, derivative_lower),
                margin_bounds::lower_bound(negated_upper, -pole, negated_derivative_upper),
            );
        }
    }
    let mut first_failed = None;
    for (order, &(lower, negated_upper)) in bounds[..degree].iter().enumerate() {
        if negated_upper > 0.0 {
            first_failed = Some(order);
            break;
        }
        if lower < 0.0 {
            return Err(IndeterminateMargin { order });
        }
    }
    Ok(ChainMargins {
        values,
        degree,
        first_failed,
    })
}

mod margin_bounds {
    // Finite nonzero values are odd significands times powers of two.
    fn binary_parts(value: f64) -> (u128, i32) {
        let bits = value.to_bits();
        let biased = ((bits >> 52) & 0x7ff) as i32;
        let fraction = bits & ((1 << 52) - 1);
        let significand = fraction + (u64::from(biased != 0) << 52);
        let zeros = significand.trailing_zeros();
        (
            u128::from(significand >> zeros),
            biased.max(1) - 1075 + zeros as i32,
        )
    }

    fn exact_product(left: f64, right: f64, product: f64) -> bool {
        if product == 0.0 {
            return left == 0.0 || right == 0.0;
        }
        let (l, le) = binary_parts(left);
        let (r, re) = binary_parts(right);
        binary_parts(product) == (l * r, le + re)
    }

    pub(super) fn lower_bound(addend: f64, gain: f64, derivative: f64) -> f64 {
        let product = gain * derivative;
        if !product.is_finite() {
            return f64::NEG_INFINITY;
        }
        let product = if exact_product(gain, derivative, product) {
            product
        } else {
            product.next_down()
        };
        let sum = addend + product;
        if !sum.is_finite() {
            // Saturate positive overflow at a representable lower bound.
            return sum.min(f64::MAX);
        }
        // FastTwoSum recovers the addition residual with the larger magnitude first.
        let (large, small) = if addend.abs() >= product.abs() {
            (addend, product)
        } else {
            (product, addend)
        };
        let rounds_up = small < sum - large;
        if rounds_up {
            sum.next_down()
        } else {
            sum
        }
    }
}
