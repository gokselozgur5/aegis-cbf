//! Maps actuator box rows back to the original axis and bound side.

use crate::boxbounds::{validate_limits, BoxBounds, BoxBoundsError};

/// Inclusive actuator bound selected by a row or an active component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundSide {
    /// The lower limit of the axis.
    Lower,
    /// The upper limit of the axis.
    Upper,
}

/// Original actuator axis and bound side for one inequality row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowBound {
    /// Axis index in the original actuator coordinates.
    pub axis: usize,
    /// Bound direction encoded by the row.
    pub side: BoundSide,
}

/// Active bound of one actuator component, identified independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveBound {
    /// The command lies strictly inside both limits.
    Interior,
    /// The command sits on or beyond the lower limit only.
    Lower,
    /// The command sits on or beyond the upper limit only.
    Upper,
    /// Both limits are active because the axis is fixed.
    Fixed,
}

/// Failure to map a box row or identify an active bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxMapError {
    /// An actuator limit pair is invalid.
    ActuatorBounds(BoxBoundsError),
    /// The box declares more active rows than its storage holds.
    InvalidActiveRows { active_rows: usize, capacity: usize },
    /// The requested row is outside the leading active block.
    RowOutOfRange { row: usize, active_rows: usize },
    /// The row is not a single signed unit actuator bound.
    UnmappedRow { row: usize },
    /// The command is NaN or infinite on this axis.
    NonFiniteCommand { axis: usize },
    /// A reduced column names an axis outside the original dimension.
    AxisOutOfRange { axis: usize, dimension: usize },
    /// Two reduced columns name the same original axis.
    DuplicateAxis { axis: usize },
}

fn map_coefficients<const K: usize>(
    coefficients: &[f64; K],
    axes: &[usize; K],
    row: usize,
) -> Result<RowBound, BoxMapError> {
    let mut found = None;
    for (column, &value) in coefficients.iter().enumerate() {
        if !value.is_finite() {
            return Err(BoxMapError::UnmappedRow { row });
        }
        if value == 0.0 {
            continue;
        }
        if found.is_some() || (value != 1.0 && value != -1.0) {
            return Err(BoxMapError::UnmappedRow { row });
        }
        let side = if value < 0.0 {
            BoundSide::Lower
        } else {
            BoundSide::Upper
        };
        found = Some(RowBound {
            axis: axes[column],
            side,
        });
    }
    found.ok_or(BoxMapError::UnmappedRow { row })
}

/// Maps a leading box row in the original actuator coordinates.
pub fn map_row<const N: usize, const M: usize>(
    bounds: &BoxBounds<N, M>,
    row: usize,
) -> Result<RowBound, BoxMapError> {
    if bounds.active_rows > M {
        return Err(BoxMapError::InvalidActiveRows {
            active_rows: bounds.active_rows,
            capacity: M,
        });
    }
    if row >= bounds.active_rows {
        return Err(BoxMapError::RowOutOfRange {
            row,
            active_rows: bounds.active_rows,
        });
    }
    map_coefficients(&bounds.a.data[row], &core::array::from_fn(|axis| axis), row)
}

fn validate_reduced_axes<const N: usize, const K: usize>(
    axes: &[usize; K],
) -> Result<(), BoxMapError> {
    for (column, &axis) in axes.iter().enumerate() {
        if axis >= N {
            return Err(BoxMapError::AxisOutOfRange { axis, dimension: N });
        }
        if axes[..column].contains(&axis) {
            return Err(BoxMapError::DuplicateAxis { axis });
        }
    }
    Ok(())
}

/// Maps a box row after disabled axes were removed from the input.
///
/// `axes[column]` is the original actuator axis of reduced column `column`.
pub fn map_reduced_row<const N: usize, const K: usize>(
    coefficients: &[f64; K],
    axes: &[usize; K],
    row: usize,
) -> Result<RowBound, BoxMapError> {
    validate_reduced_axes::<N, K>(axes)?;
    map_coefficients(coefficients, axes, row)
}

/// Identifies the active bound of one component from asymmetric limits.
pub fn active_bound(
    value: f64,
    lower: f64,
    upper: f64,
    axis: usize,
) -> Result<ActiveBound, BoxMapError> {
    validate_limits(axis, lower, upper).map_err(BoxMapError::ActuatorBounds)?;
    if !value.is_finite() {
        return Err(BoxMapError::NonFiniteCommand { axis });
    }
    let lower_active = value <= lower;
    let upper_active = value >= upper;
    Ok(match (lower_active, upper_active) {
        (true, true) => ActiveBound::Fixed,
        (true, false) => ActiveBound::Lower,
        (false, true) => ActiveBound::Upper,
        (false, false) => ActiveBound::Interior,
    })
}

/// Identifies the active bound of every component independently.
pub fn active_bounds<const N: usize>(
    command: [f64; N],
    lower: [f64; N],
    upper: [f64; N],
) -> Result<[ActiveBound; N], BoxMapError> {
    let mut sides = [ActiveBound::Interior; N];
    for axis in 0..N {
        sides[axis] = active_bound(command[axis], lower[axis], upper[axis], axis)?;
    }
    Ok(sides)
}
