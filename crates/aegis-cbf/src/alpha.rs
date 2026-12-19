//! Bounded extended class-`K_inf` barrier gains.

/// Failure to construct or evaluate a barrier gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainError {
    /// The coefficient must be finite and strictly positive.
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
