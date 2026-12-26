//! Bounded extended class-`K_inf` barrier gains.

/// Failure to construct or evaluate a barrier gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainError {
    /// The coefficient or piecewise-linear curve is invalid.
    InvalidCoefficient,
    /// The barrier value must be finite.
    NonFiniteInput,
    /// The gain overflowed or a nonzero result rounded to zero.
    UnrepresentableResult,
}

/// A positive linear or cubic extended class-`K_inf` gain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarrierGain(f64, Shape);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Linear,
    Cubic,
}

impl BarrierGain {
    /// Constructs the gain `coefficient * h`.
    pub fn linear(coefficient: f64) -> Result<Self, GainError> {
        Self::new(coefficient, Shape::Linear)
    }

    /// Constructs the gain `coefficient * h^3`.
    pub fn cubic(coefficient: f64) -> Result<Self, GainError> {
        Self::new(coefficient, Shape::Cubic)
    }

    fn new(coefficient: f64, shape: Shape) -> Result<Self, GainError> {
        if !coefficient.is_finite() || coefficient <= 0.0 {
            return Err(GainError::InvalidCoefficient);
        }
        Ok(Self(coefficient, shape))
    }

    /// Evaluates the gain, rejecting overflow and loss of sign through underflow.
    pub fn evaluate(self, h: f64) -> Result<f64, GainError> {
        if !h.is_finite() {
            return Err(GainError::NonFiniteInput);
        }
        let linear = self.0 * h;
        let value = match self.1 {
            Shape::Linear => linear,
            Shape::Cubic => (linear * h) * h,
        };
        if !value.is_finite() || (value == 0.0 && h != 0.0) {
            return Err(GainError::UnrepresentableResult);
        }
        Ok(value)
    }
}

/// An allocation-free extended class-`K_inf` gain defined by ordered knots.
///
/// The first and last segment slopes extend the curve beyond its outer knots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PiecewiseLinearGain<const N: usize> {
    knots: [(f64, f64); N],
}

impl<const N: usize> PiecewiseLinearGain<N> {
    /// Constructs a gain from `(barrier value, gain value)` pairs.
    ///
    /// At least two finite knots are required, including `(0, 0)`. Both
    /// coordinates must increase strictly, and each segment must have a finite,
    /// positive representable slope over a finite input span.
    pub fn new(knots: [(f64, f64); N]) -> Result<Self, GainError> {
        if N < 2 {
            return Err(GainError::InvalidCoefficient);
        }

        let mut has_origin = false;
        for &(input, value) in &knots {
            if !input.is_finite() || !value.is_finite() {
                return Err(GainError::InvalidCoefficient);
            }
            has_origin |= input == 0.0 && value == 0.0;
        }
        if !has_origin {
            return Err(GainError::InvalidCoefficient);
        }

        for pair in knots.windows(2) {
            let (left_input, left_value) = pair[0];
            let (right_input, right_value) = pair[1];
            let span = right_input - left_input;
            if !span.is_finite() || span <= 0.0 || right_value <= left_value {
                return Err(GainError::InvalidCoefficient);
            }
            let slope = (right_value - left_value) / span;
            if !slope.is_finite() || slope <= 0.0 {
                return Err(GainError::InvalidCoefficient);
            }
        }
        Ok(Self { knots })
    }

    /// Evaluates the gain, rejecting overflow and loss of sign through underflow.
    ///
    /// Results never decrease as `h` increases, although rounding can map
    /// neighboring inputs to the same value.
    pub fn evaluate(&self, h: f64) -> Result<f64, GainError> {
        if !h.is_finite() {
            return Err(GainError::NonFiniteInput);
        }
        if h == 0.0 {
            return Ok(h);
        }

        let upper = self.knots.partition_point(|&(input, _)| input < h);
        if let Some(&(input, value)) = self.knots.get(upper) {
            if h == input {
                return Ok(value);
            }
        }

        let right = upper.clamp(1, N - 1);
        let (left_input, left_value) = self.knots[right - 1];
        let (right_input, right_value) = self.knots[right];
        let slope = (right_value - left_value) / (right_input - left_input);
        // One anchor per segment keeps rounding monotone. The knot closer to
        // zero limits cancellation.
        let (anchor_input, anchor_value) = if left_input.abs() <= right_input.abs() {
            (left_input, left_value)
        } else {
            (right_input, right_value)
        };
        let value = anchor_value + slope * (h - anchor_input);
        // Rounding must not carry a result past the knots that bound it.
        let (floor, ceiling) = if h > right_input {
            (right_value, f64::INFINITY)
        } else if h < left_input {
            (f64::NEG_INFINITY, left_value)
        } else {
            (left_value, right_value)
        };
        let value = value.clamp(floor, ceiling);
        if !value.is_finite() || value == 0.0 {
            return Err(GainError::UnrepresentableResult);
        }
        Ok(value)
    }
}
