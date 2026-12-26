//! Bounded discretization of offline state and action domains.

use std::{error::Error, fmt};

/// Maximum number of state or action axes.
pub const MAX_DIMENSION: usize = 64;

/// Maximum product of axis node counts stored by one grid.
pub const MAX_GRID_CELLS: usize = 1_000_000;

/// Failure to build or query a discrete domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridError {
    DimensionOutOfRange,
    Length { expected: usize, actual: usize },
    NonFinite,
    InvalidSpacing,
    InvertedBounds,
    StorageBudgetExceeded,
    IndexOutOfRange,
    OffGrid,
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionOutOfRange => {
                write!(f, "expected a dimension in 1..={MAX_DIMENSION}")
            }
            Self::Length { expected, actual } => {
                write!(f, "expected {expected} entries, found {actual}")
            }
            Self::NonFinite => f.write_str("expected finite bounds and spacing"),
            Self::InvalidSpacing => {
                f.write_str("expected a finite positive spacing that separates neighbouring nodes")
            }
            Self::InvertedBounds => f.write_str("upper bound is below lower bound"),
            Self::StorageBudgetExceeded => {
                write!(f, "grid product exceeds {MAX_GRID_CELLS} cells")
            }
            Self::IndexOutOfRange => f.write_str("grid index is outside the domain"),
            Self::OffGrid => f.write_str("point is not a node of this grid"),
        }
    }
}

impl Error for GridError {}

/// Counts inclusive nodes on one bounded axis.
pub fn axis_nodes(lower: f64, upper: f64, spacing: f64) -> Result<usize, GridError> {
    if !lower.is_finite() || !upper.is_finite() || !spacing.is_finite() {
        return Err(GridError::NonFinite);
    }
    if spacing <= 0.0 {
        return Err(GridError::InvalidSpacing);
    }
    if lower > upper {
        return Err(GridError::InvertedBounds);
    }
    let span = upper - lower;
    if !span.is_finite() {
        return Err(GridError::NonFinite);
    }
    let mut steps = (span / spacing).floor();
    let next = lower + (steps + 1.0) * spacing;
    if next.is_finite() && next <= upper {
        steps += 1.0;
    }
    if !steps.is_finite() || steps < 0.0 || steps >= MAX_GRID_CELLS as f64 {
        return Err(GridError::StorageBudgetExceeded);
    }
    Ok(steps as usize + 1)
}

/// Inclusive axis-aligned samples of a bounded domain.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    lower: Vec<f64>,
    upper: Vec<f64>,
    spacing: Vec<f64>,
    counts: Vec<usize>,
    cells: usize,
}

impl Grid {
    /// Builds a regular grid whose node product stays within [`MAX_GRID_CELLS`].
    pub fn new(lower: &[f64], upper: &[f64], spacing: &[f64]) -> Result<Self, GridError> {
        let dim = lower.len();
        if !(1..=MAX_DIMENSION).contains(&dim) {
            return Err(GridError::DimensionOutOfRange);
        }
        for values in [upper, spacing] {
            if values.len() != dim {
                return Err(GridError::Length {
                    expected: dim,
                    actual: values.len(),
                });
            }
        }
        let mut counts = Vec::with_capacity(dim);
        let mut cells = 1usize;
        for axis in 0..dim {
            let nodes = axis_nodes(lower[axis], upper[axis], spacing[axis])?;
            cells = cells
                .checked_mul(nodes)
                .filter(|&product| product <= MAX_GRID_CELLS)
                .ok_or(GridError::StorageBudgetExceeded)?;
            // Far from zero, a small step can round two neighbours to one value.
            let node = |k: usize| lower[axis] + k as f64 * spacing[axis];
            if (0..nodes - 1).any(|k| node(k + 1) <= node(k)) {
                return Err(GridError::InvalidSpacing);
            }
            counts.push(nodes);
        }
        Ok(Self {
            lower: lower.to_vec(),
            upper: upper.to_vec(),
            spacing: spacing.to_vec(),
            counts,
            cells,
        })
    }

    /// Returns the number of stored nodes.
    pub fn cell_count(&self) -> usize {
        self.cells
    }

    /// Returns the number of axes.
    pub fn dimension(&self) -> usize {
        self.counts.len()
    }

    /// Configured lower bound, upper bound, spacing and node count of one axis.
    pub(crate) fn axis(&self, axis: usize) -> (f64, f64, f64, usize) {
        let (lower, upper) = (self.lower[axis], self.upper[axis]);
        (lower, upper, self.spacing[axis], self.counts[axis])
    }

    /// Maps a linear index to the corresponding node, last axis fastest.
    pub fn point(&self, index: usize) -> Result<Vec<f64>, GridError> {
        if index >= self.cells {
            return Err(GridError::IndexOutOfRange);
        }
        let mut remaining = index;
        let mut coords = vec![0usize; self.counts.len()];
        for axis in (0..self.counts.len()).rev() {
            coords[axis] = remaining % self.counts[axis];
            remaining /= self.counts[axis];
        }
        Ok(coords
            .iter()
            .enumerate()
            .map(|(axis, &coord)| self.lower[axis] + coord as f64 * self.spacing[axis])
            .collect())
    }

    /// Recovers the linear index of a node that lies on this grid.
    pub fn index_of(&self, point: &[f64]) -> Result<usize, GridError> {
        if point.len() != self.counts.len() {
            return Err(GridError::Length {
                expected: self.counts.len(),
                actual: point.len(),
            });
        }
        if point.iter().any(|value| !value.is_finite()) {
            return Err(GridError::NonFinite);
        }
        let mut index = 0usize;
        for (axis, &value) in point.iter().enumerate() {
            let (lower, _, spacing, count) = self.axis(axis);
            let coord = ((value - lower) / spacing).round();
            // Rounding can leave the estimate one node away from the match.
            let node = [coord - 1.0, coord, coord + 1.0]
                .into_iter()
                .filter(|&candidate| candidate >= 0.0 && candidate < count as f64)
                .find(|&candidate| lower + candidate * spacing == value)
                .ok_or(GridError::OffGrid)? as usize;
            index = index * self.counts[axis] + node;
        }
        Ok(index)
    }

    /// Enumerates every node of this grid in linear-index order.
    pub fn samples(&self) -> Result<Vec<Vec<f64>>, GridError> {
        (0..self.cells).map(|index| self.point(index)).collect()
    }
}
