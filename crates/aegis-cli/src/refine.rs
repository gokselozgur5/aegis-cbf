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

/// Rejects a fine grid that does not contain every coarse node.
fn check_nested(coarse: &[Axis], fine: &[Axis]) -> Result<(), RefineError> {
    if coarse.len() != fine.len() {
        return Err(RefineError::Dimension {
            expected: coarse.len(),
            actual: fine.len(),
        });
    }
    for (axis, (wide, narrow)) in coarse.iter().zip(fine).enumerate() {
        if let (Some(wide), Some(narrow)) = (wide.spacing, narrow.spacing) {
            let ratio = wide / narrow;
            if ratio.round() < 1.0 || (ratio - ratio.round()).abs() > SLACK * ratio {
                return Err(RefineError::Spacing { axis });
            }
        }
        let slack = SLACK * narrow.spacing.unwrap_or(0.0);
        if (wide.lower - narrow.lower).abs() > slack || (wide.upper - narrow.upper).abs() > slack {
            return Err(RefineError::Bounds { axis });
        }
    }
    Ok(())
}

/// Linear index of the fine node at the position of a coarse node.
fn fine_index(fine: &Grid, axes: &[Axis], point: &[f64]) -> Result<usize, GridError> {
    let mut target = Vec::with_capacity(point.len());
    for (axis, (layout, &value)) in axes.iter().zip(point).enumerate() {
        let node = layout
            .spacing
            .map_or(0.0, |step| ((value - layout.lower) / step).round());
        target.push(fine.point(node as usize * layout.stride)?[axis]);
    }
    fine.index_of(&target)
}

/// Why the caller's analysis dropped a fine node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsafeCause {
    /// A transition from the node leaves the domain.
    OutOfDomain,
    /// No control is available at the node.
    MissingControl,
}

/// One coarse node and the fine node at the same position.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedNode {
    pub coarse: usize,
    pub fine: usize,
    pub point: Vec<f64>,
    pub coarse_safe: bool,
    pub fine_safe: bool,
    /// Whether an axis neighbor on the coarse grid has the other membership.
    pub on_boundary: bool,
}

/// Differences found on the shared nodes of two grids.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refinement {
    /// Number of nodes present on both grids.
    pub shared: usize,
    /// Nodes whose membership differs with no other reported cause.
    pub resolution: Vec<SharedNode>,
    /// Fine nodes unsafe because a transition leaves the domain.
    pub out_of_domain: Vec<SharedNode>,
    /// Fine nodes unsafe because no control is available.
    pub missing_control: Vec<SharedNode>,
}

impl Refinement {
    /// Number of resolution changes that touch the coarse safe boundary.
    pub fn boundary_changes(&self) -> usize {
        self.resolution
            .iter()
            .filter(|node| node.on_boundary)
            .count()
    }
}

/// Whether a face neighbor of `index` differs from it in `mask`.
fn on_boundary(axes: &[Axis], mask: &[bool], index: usize) -> bool {
    axes.iter().any(|axis| {
        let node = index / axis.stride % axis.count;
        let below = node > 0 && mask[index - axis.stride] != mask[index];
        below || node + 1 < axis.count && mask[index + axis.stride] != mask[index]
    })
}

/// Compares the safe masks of two nested grids on their shared nodes.
///
/// `fine_causes` has one entry per fine node and must be `None` on safe nodes.
/// A shared node with a cause is listed under it, whatever its coarse state.
pub fn compare(
    coarse: &Grid,
    coarse_safe: &[bool],
    fine: &Grid,
    fine_safe: &[bool],
    fine_causes: &[Option<UnsafeCause>],
) -> Result<Refinement, RefineError> {
    for (grid, mask) in [(coarse, coarse_safe), (fine, fine_safe)] {
        check_length(grid, mask.len())?;
    }
    check_length(fine, fine_causes.len())?;
    let mut entries = fine_safe.iter().zip(fine_causes);
    if let Some(index) = entries.position(|(&safe, cause)| safe && cause.is_some()) {
        return Err(RefineError::SafeWithCause { index });
    }
    let (wide, narrow) = (axes(coarse)?, axes(fine)?);
    check_nested(&wide, &narrow)?;
    let mut report = Refinement::default();
    for (index, &before) in coarse_safe.iter().enumerate() {
        let point = coarse.point(index)?;
        let shared = fine_index(fine, &narrow, &point)?;
        let node = SharedNode {
            coarse: index,
            fine: shared,
            point,
            coarse_safe: before,
            fine_safe: fine_safe[shared],
            on_boundary: on_boundary(&wide, coarse_safe, index),
        };
        report.shared += 1;
        match fine_causes[shared] {
            Some(UnsafeCause::OutOfDomain) => report.out_of_domain.push(node),
            Some(UnsafeCause::MissingControl) => report.missing_control.push(node),
            None if node.coarse_safe != node.fine_safe => report.resolution.push(node),
            None => {}
        }
    }
    Ok(report)
}

fn check_length(grid: &Grid, actual: usize) -> Result<(), RefineError> {
    let expected = grid.cell_count();
    if actual != expected {
        return Err(RefineError::Length { expected, actual });
    }
    Ok(())
}
