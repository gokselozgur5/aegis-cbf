//! Allocation-free composition of linear envelope constraints.

/// Failure to assemble a constraint set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposeError {
    /// Coefficient and bound slices have different lengths.
    RowCountMismatch,
    /// A coefficient or bound in this source row is nonfinite.
    NonFiniteRow { row: usize },
}

/// A borrowed block of inequalities in the original input coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeRows<'a, const N: usize> {
    a: &'a [[f64; N]],
    b: &'a [[f64; 1]],
}

impl<'a, const N: usize> EnvelopeRows<'a, N> {
    /// Validates rows of the form `a * u <= b`.
    pub fn new(a: &'a [[f64; N]], b: &'a [[f64; 1]]) -> Result<Self, ComposeError> {
        if a.len() != b.len() {
            return Err(ComposeError::RowCountMismatch);
        }
        for (row, (coefficients, [bound])) in a.iter().zip(b).enumerate() {
            if !bound.is_finite() || coefficients.iter().any(|value| !value.is_finite()) {
                return Err(ComposeError::NonFiniteRow { row });
            }
        }
        Ok(Self { a, b })
    }

    /// Returns the validated coefficient rows and their corresponding bounds.
    pub fn as_slices(&self) -> (&[[f64; N]], &[[f64; 1]]) {
        (self.a, self.b)
    }
}
