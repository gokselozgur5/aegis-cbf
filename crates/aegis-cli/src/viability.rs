//! Discrete viability updates over the nodes of a sampled domain.
//!
//! A successor is safe only if it is exactly a node still in the set. Points
//! outside or between nodes are unsafe: nothing is clamped or snapped.

use crate::grid::{Grid, GridError};

/// Failure to run a viability update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViabilityError {
    SetLength { expected: usize, actual: usize },
    NoActions,
    Grid(GridError),
}

fn check_inputs<A>(grid: &Grid, set: &[bool], actions: &[A]) -> Result<(), ViabilityError> {
    if set.len() != grid.cell_count() {
        return Err(ViabilityError::SetLength {
            expected: grid.cell_count(),
            actual: set.len(),
        });
    }
    if actions.is_empty() {
        return Err(ViabilityError::NoActions);
    }
    Ok(())
}

/// Keeps each node of `set` that has an action leading back into `set`.
/// `step` gives the successor; actions are tried in order until one stays.
pub fn viability_update<A>(
    grid: &Grid,
    set: &[bool],
    actions: &[A],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
) -> Result<Vec<bool>, ViabilityError> {
    check_inputs(grid, set, actions)?;
    let mut next = vec![false; set.len()];
    for (index, _) in set.iter().enumerate().filter(|(_, &member)| member) {
        let point = grid.point(index).map_err(ViabilityError::Grid)?;
        for action in actions {
            match grid.index_of(&step(&point, action)) {
                Ok(successor) if set[successor] => {
                    next[index] = true;
                    break;
                }
                Ok(_) | Err(GridError::OffGrid) => {}
                Err(error) => return Err(ViabilityError::Grid(error)),
            }
        }
    }
    Ok(next)
}
