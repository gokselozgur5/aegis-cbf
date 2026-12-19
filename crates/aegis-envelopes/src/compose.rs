//! Allocation-free composition of linear envelope constraints.

use aegis_linalg::{ColVec, Mat};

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
    /// The combined inequalities exceed the output row budget.
    CapacityExceeded,
    /// Sources require different values on the same fixed axis.
    ConflictingFixed { axis: usize },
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

/// Fixed-capacity inequalities and coordinate equalities in the original input space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeSet<const N: usize, const M: usize> {
    /// Coefficients of the leading `active_rows` inequalities.
    pub a: Mat<M, N>,
    /// Upper bounds of the leading `active_rows` inequalities.
    pub b: ColVec<M>,
    /// Number of inequalities occupying the row budget.
    pub active_rows: usize,
    /// Every populated entry requires the corresponding input to equal that value.
    pub fixed: [Option<f64>; N],
}

/// Combines validated blocks in source order, preserving row order within each block.
///
/// Equalities use no inequality capacity. General inequality feasibility is left to the solver.
pub fn compose<const N: usize, const M: usize>(
    sources: &[EnvelopeRows<'_, N>],
) -> Result<EnvelopeSet<N, M>, ComposeError> {
    let mut active_rows = 0;
    let mut fixed = [None; N];
    for source in sources {
        if source.a.len() > M - active_rows {
            return Err(ComposeError::CapacityExceeded);
        }
        active_rows += source.a.len();
        for (axis, (merged, &value)) in fixed.iter_mut().zip(source.fixed).enumerate() {
            let Some(value) = value else { continue };
            if merged.is_some_and(|existing| existing != value) {
                return Err(ComposeError::ConflictingFixed { axis });
            }
            *merged = Some(value);
        }
    }

    let mut a = [[0.0; N]; M];
    let mut b = [[0.0; 1]; M];
    let mut start = 0;
    for source in sources {
        let end = start + source.a.len();
        a[start..end].copy_from_slice(source.a);
        b[start..end].copy_from_slice(source.b);
        start = end;
    }
    Ok(EnvelopeSet {
        a: Mat { data: a },
        b: Mat { data: b },
        active_rows,
        fixed,
    })
}
