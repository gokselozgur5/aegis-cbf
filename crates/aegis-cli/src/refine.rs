//! Comparison of viability masks on nested state grids.

use std::{error::Error, fmt};

use crate::grid::{Grid, GridError};

/// Failure to compare two grid results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefineError {
    Dimension { expected: usize, actual: usize },
    Length { expected: usize, actual: usize },
    Spacing { axis: usize },
    Bounds { axis: usize },
    SafeWithCause { index: usize },
    Grid(GridError),
}

impl fmt::Display for RefineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dimension { expected, actual } => {
                write!(f, "expected a {expected}-axis fine grid, found {actual}")
            }
            Self::Length { expected, actual } => {
                write!(f, "expected {expected} entries, found {actual}")
            }
            Self::Spacing { axis } => write!(
                f,
                "fine spacing does not divide coarse spacing on axis {axis}"
            ),
            Self::Bounds { axis } => write!(f, "grid bounds differ on axis {axis}"),
            Self::SafeWithCause { index } => {
                write!(f, "safe fine node {index} carries an unsafe cause")
            }
            Self::Grid(error) => error.fmt(f),
        }
    }
}

impl Error for RefineError {}

impl From<GridError> for RefineError {
    fn from(error: GridError) -> Self {
        Self::Grid(error)
    }
}

/// Relative slack for rounding in node coordinates.
const SLACK: f64 = 1e-9;

/// Node layout of one axis, recovered from the grid's nodes.
struct Axis {
    lower: f64,
    upper: f64,
    spacing: Option<f64>,
    stride: usize,
    count: usize,
}

fn axes(grid: &Grid) -> Result<Vec<Axis>, GridError> {
    let first = grid.point(0)?;
    let last = grid.point(grid.cell_count() - 1)?;
    let mut stride = 1;
    let mut axes = Vec::with_capacity(first.len());
    for (&lower, &upper) in first.iter().zip(&last).rev() {
        let spacing = if upper > lower {
            Some(grid.point(stride)?[first.len() - 1 - axes.len()] - lower)
        } else {
            None
        };
        let count = spacing.map_or(1, |step| ((upper - lower) / step).round() as usize + 1);
        axes.push(Axis {
            lower,
            upper,
            spacing,
            stride,
            count,
        });
        stride *= count;
    }
    axes.reverse();
    Ok(axes)
}
