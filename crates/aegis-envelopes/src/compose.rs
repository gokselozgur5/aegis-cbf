//! Allocation-free composition of linear envelope constraints.

use crate::boxbounds::BoxBounds;

/// Failure to assemble a constraint set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposeError {
    /// Coefficient and bound slices have different lengths.
    RowCountMismatch,
    /// A box declares more active rows than its storage holds.
    InvalidActiveRows { active_rows: usize, capacity: usize },
    /// The fixed value on this axis is nonfinite.
    NonFiniteFixed { axis: usize },
    /// A coefficient or bound in this source row is nonfinite.
    NonFiniteRow { row: usize },
}

/// A borrowed block of inequalities in the original input coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeRows<'a, const N: usize> {
    a: &'a [[f64; N]],
    b: &'a [[f64; 1]],
    fixed: &'a [Option<f64>],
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
        Ok(Self { a, b, fixed: &[] })
    }

    /// Borrows the active rows and fixed coordinates of a box or slew intersection.
    pub fn from_box<const M: usize>(bounds: &'a BoxBounds<N, M>) -> Result<Self, ComposeError> {
        let count = bounds.active_rows;
        if count > M {
            return Err(ComposeError::InvalidActiveRows {
                active_rows: count,
                capacity: M,
            });
        }
        let mut source = Self::new(&bounds.a.data[..count], &bounds.b.data[..count])?;
        for (axis, fixed) in bounds.fixed.iter().enumerate() {
            if fixed.is_some_and(|value| !value.is_finite()) {
                return Err(ComposeError::NonFiniteFixed { axis });
            }
        }
        source.fixed = &bounds.fixed;
        Ok(source)
    }
}
