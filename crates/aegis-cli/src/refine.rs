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
