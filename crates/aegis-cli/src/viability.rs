//! Discrete viability updates over the nodes of a sampled domain.
//!
//! A successor is safe only if it is exactly a node still in the set. Points
//! outside or between nodes are unsafe: nothing is clamped or snapped.

use std::{error::Error, fmt};

use serde::{Deserialize, Serialize};

use crate::grid::{Grid, GridError};
use crate::refine::UnsafeCause;

/// Failure to run a viability update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViabilityError {
    SetLength { expected: usize, actual: usize },
    NoActions,
    WitnessLength { expected: usize, actual: usize },
    Grid(GridError),
}

impl fmt::Display for ViabilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SetLength { expected, actual } => {
                write!(f, "expected {expected} set entries, found {actual}")
            }
            Self::NoActions => f.write_str("expected at least one action"),
            Self::WitnessLength { expected, actual } => {
                write!(f, "expected {expected} witness entries, found {actual}")
            }
            Self::Grid(error) => error.fmt(f),
        }
    }
}

impl Error for ViabilityError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Grid(error) => Some(error),
            _ => None,
        }
    }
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

/// Whether `successor` is exactly a node still in `set`.
fn stays(grid: &Grid, set: &[bool], successor: &[f64]) -> Result<bool, ViabilityError> {
    match grid.index_of(successor) {
        Ok(index) => Ok(set[index]),
        Err(GridError::OffGrid) => Ok(false),
        Err(error) => Err(ViabilityError::Grid(error)),
    }
}

/// For each node of `set`, the index in `actions` of the first action leading
/// back into `set`. Other nodes, and nodes with no such action, hold `None`.
pub fn control_witnesses<A>(
    grid: &Grid,
    set: &[bool],
    actions: &[A],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
) -> Result<Vec<Option<usize>>, ViabilityError> {
    check_inputs(grid, set, actions)?;
    let mut witnesses = vec![None; set.len()];
    for (index, _) in set.iter().enumerate().filter(|(_, &member)| member) {
        let point = grid.point(index).map_err(ViabilityError::Grid)?;
        for (choice, action) in actions.iter().enumerate() {
            if stays(grid, set, &step(&point, action))? {
                witnesses[index] = Some(choice);
                break;
            }
        }
    }
    Ok(witnesses)
}

/// Keeps each node of `set` that has an action leading back into `set`.
/// `step` gives the successor; actions are tried in order until one stays.
pub fn viability_update<A>(
    grid: &Grid,
    set: &[bool],
    actions: &[A],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
) -> Result<Vec<bool>, ViabilityError> {
    let witnesses = control_witnesses(grid, set, actions, step)?;
    Ok(witnesses.iter().map(Option::is_some).collect())
}

/// Rechecks a witness table by applying only the named action of each node in
/// `set`. Returns the first node whose witness is missing, names no action or
/// leaves `set`. Entries for nodes outside `set` are ignored.
pub fn first_counterexample<A>(
    grid: &Grid,
    set: &[bool],
    actions: &[A],
    witnesses: &[Option<usize>],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
) -> Result<Option<usize>, ViabilityError> {
    check_inputs(grid, set, actions)?;
    if witnesses.len() != set.len() {
        return Err(ViabilityError::WitnessLength {
            expected: set.len(),
            actual: witnesses.len(),
        });
    }
    for (index, _) in set.iter().enumerate().filter(|(_, &member)| member) {
        let point = grid.point(index).map_err(ViabilityError::Grid)?;
        let holds = match witnesses[index].and_then(|choice| actions.get(choice)) {
            Some(action) => stays(grid, set, &step(&point, action))?,
            None => false,
        };
        if !holds {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

/// Whether `successor` is outside the configured bounds. On each axis, the last
/// grid node is inside, even when rounding puts it past the upper bound.
fn leaves_domain(grid: &Grid, successor: &[f64]) -> Result<bool, ViabilityError> {
    match grid.index_of(successor) {
        Ok(_) => Ok(false),
        Err(GridError::OffGrid) => Ok(successor.iter().enumerate().any(|(axis, &value)| {
            let (lower, upper, spacing, count) = grid.axis(axis);
            let last = lower + (count - 1) as f64 * spacing;
            value < lower || value > upper.max(last)
        })),
        Err(error) => Err(ViabilityError::Grid(error)),
    }
}

/// Why each node outside `set`, the final safe mask, is unsafe. In order:
///
/// - a node in `set` has no cause;
/// - with no actions, every other node is [`UnsafeCause::MissingControl`];
/// - otherwise a node is [`UnsafeCause::OutOfDomain`] when every action leads
///   outside the configured bounds, and has no cause when one does not. A
///   successor between nodes is inside the domain.
pub fn unsafe_causes<A>(
    grid: &Grid,
    set: &[bool],
    actions: &[A],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
) -> Result<Vec<Option<UnsafeCause>>, ViabilityError> {
    match check_inputs(grid, set, actions) {
        Ok(()) | Err(ViabilityError::NoActions) => {}
        Err(error) => return Err(error),
    }
    let mut causes = vec![None; set.len()];
    for (index, _) in set.iter().enumerate().filter(|(_, &member)| !member) {
        if actions.is_empty() {
            causes[index] = Some(UnsafeCause::MissingControl);
            continue;
        }
        let point = grid.point(index).map_err(ViabilityError::Grid)?;
        let mut all_leave = true;
        for action in actions {
            if !leaves_domain(grid, &step(&point, action))? {
                all_leave = false;
                break;
            }
        }
        if all_leave {
            causes[index] = Some(UnsafeCause::OutOfDomain);
        }
    }
    Ok(causes)
}

/// Why an iteration stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum ViabilityStatus {
    /// The last update left the set unchanged.
    FixedPoint,
    /// The update budget ran out before an unchanged update was seen.
    LimitReached,
}

/// Set left by an iteration, with the number of updates applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Viability {
    pub set: Vec<bool>,
    pub updates: usize,
    pub status: ViabilityStatus,
}

/// Updates the constraint set until it stops changing, at most `limit` times.
///
/// The update that confirms a fixed point counts towards `limit`.
pub fn iterate_viability<A>(
    grid: &Grid,
    constraint: &[bool],
    actions: &[A],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
    limit: usize,
) -> Result<Viability, ViabilityError> {
    check_inputs(grid, constraint, actions)?;
    let mut set = constraint.to_vec();
    for updates in 1..=limit {
        let next = viability_update(grid, &set, actions, &step)?;
        let unchanged = next == set;
        set = next;
        if unchanged {
            return Ok(Viability {
                set,
                updates,
                status: ViabilityStatus::FixedPoint,
            });
        }
    }
    Ok(Viability {
        set,
        updates: limit,
        status: ViabilityStatus::LimitReached,
    })
}

/// Maximum number of actions one checkpoint stores.
pub const MAX_CHECKPOINT_ACTIONS: usize = 4096;

/// Failure to take or resume a checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeError {
    GridMismatch,
    ActionsMismatch,
    TooManyActions { actual: usize },
    Viability(ViabilityError),
}

impl fmt::Display for ResumeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GridMismatch => f.write_str("grid differs from the checkpoint grid"),
            Self::ActionsMismatch => f.write_str("actions differ from the checkpoint actions"),
            Self::TooManyActions { actual } => write!(
                f,
                "expected at most {MAX_CHECKPOINT_ACTIONS} actions, found {actual}"
            ),
            Self::Viability(error) => error.fmt(f),
        }
    }
}

impl Error for ResumeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Viability(error) => Some(error),
            _ => None,
        }
    }
}

/// An iteration held in memory with the discretization that produced it.
///
/// Holds at most one mask entry per grid node and [`MAX_CHECKPOINT_ACTIONS`]
/// actions. The dynamics are not recorded: resume with the same `step`.
#[derive(Clone, Debug, PartialEq)]
pub struct ViabilityCheckpoint<A> {
    grid: Grid,
    actions: Vec<A>,
    run: Viability,
}

impl<A> ViabilityCheckpoint<A> {
    /// The mask, total update count and status reached so far.
    pub fn run(&self) -> &Viability {
        &self.run
    }
}

/// Runs [`iterate_viability`] and keeps what is needed to continue it.
pub fn checkpoint_viability<A: Copy>(
    grid: &Grid,
    constraint: &[bool],
    actions: &[A],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
    limit: usize,
) -> Result<ViabilityCheckpoint<A>, ResumeError> {
    if actions.len() > MAX_CHECKPOINT_ACTIONS {
        return Err(ResumeError::TooManyActions {
            actual: actions.len(),
        });
    }
    let run = iterate_viability(grid, constraint, actions, step, limit)
        .map_err(ResumeError::Viability)?;
    Ok(ViabilityCheckpoint {
        grid: grid.clone(),
        actions: actions.to_vec(),
        run,
    })
}

/// Continues a checkpoint on an identical grid and action list.
///
/// `limit` bounds the total updates, including those already applied. A fixed
/// point, or a limit already spent, returns the checkpoint unchanged.
pub fn resume_viability<A: Copy + PartialEq>(
    checkpoint: &ViabilityCheckpoint<A>,
    grid: &Grid,
    actions: &[A],
    step: impl Fn(&[f64], &A) -> Vec<f64>,
    limit: usize,
) -> Result<ViabilityCheckpoint<A>, ResumeError> {
    if *grid != checkpoint.grid {
        return Err(ResumeError::GridMismatch);
    }
    if actions != checkpoint.actions {
        return Err(ResumeError::ActionsMismatch);
    }
    let done = checkpoint.run.updates;
    if checkpoint.run.status == ViabilityStatus::FixedPoint || done >= limit {
        return Ok(checkpoint.clone());
    }
    let mut next = checkpoint_viability(grid, &checkpoint.run.set, actions, step, limit - done)?;
    next.run.updates += done;
    Ok(next)
}

/// Maximum size of a JSON checkpoint in bytes, above what a full grid needs.
pub const MAX_CHECKPOINT_BYTES: usize = 8 * 1024 * 1024;

const CHECKPOINT_VERSION: u32 = 1;

/// Stored form of a checkpoint. Loading rechecks every field.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CheckpointFile {
    version: u32,
    lower: Vec<f64>,
    upper: Vec<f64>,
    spacing: Vec<f64>,
    counts: Vec<usize>,
    actions: Vec<f64>,
    set: Vec<bool>,
    updates: usize,
    status: ViabilityStatus,
}

/// Failure to save or load a checkpoint.
#[derive(Debug)]
pub enum CheckpointFileError {
    NonFiniteAction,
    Json(serde_json::Error),
    TooLarge,
    Version { found: u32 },
    Grid(GridError),
    CountMismatch,
    MaskLength { expected: usize, actual: usize },
    ActionCount { actual: usize },
}

impl fmt::Display for CheckpointFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteAction => f.write_str("expected finite actions"),
            Self::Json(error) => write!(f, "invalid checkpoint JSON: {error}"),
            Self::TooLarge => write!(f, "checkpoint exceeds {MAX_CHECKPOINT_BYTES} bytes"),
            Self::Version { found } => write!(f, "unsupported checkpoint version {found}"),
            Self::Grid(error) => error.fmt(f),
            Self::CountMismatch => f.write_str("node counts differ from the grid bounds"),
            Self::MaskLength { expected, actual } => {
                write!(f, "expected {expected} mask entries, found {actual}")
            }
            Self::ActionCount { actual } => write!(
                f,
                "expected 1..={MAX_CHECKPOINT_ACTIONS} actions, found {actual}"
            ),
        }
    }
}

impl Error for CheckpointFileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Grid(error) => Some(error),
            _ => None,
        }
    }
}

/// Encodes a checkpoint as JSON. Non-finite actions are refused, since JSON
/// cannot hold them. The dynamics are not recorded.
pub fn save_checkpoint(
    checkpoint: &ViabilityCheckpoint<f64>,
) -> Result<String, CheckpointFileError> {
    if !checkpoint.actions.iter().all(|action| action.is_finite()) {
        return Err(CheckpointFileError::NonFiniteAction);
    }
    let grid = &checkpoint.grid;
    let axes: Vec<_> = (0..grid.dimension()).map(|axis| grid.axis(axis)).collect();
    let file = CheckpointFile {
        version: CHECKPOINT_VERSION,
        lower: axes.iter().map(|axis| axis.0).collect(),
        upper: axes.iter().map(|axis| axis.1).collect(),
        spacing: axes.iter().map(|axis| axis.2).collect(),
        counts: axes.iter().map(|axis| axis.3).collect(),
        actions: checkpoint.actions.clone(),
        set: checkpoint.run.set.clone(),
        updates: checkpoint.run.updates,
        status: checkpoint.run.status,
    };
    serde_json::to_string(&file).map_err(CheckpointFileError::Json)
}

/// Decodes text written by [`save_checkpoint`]. The grid is rebuilt through
/// [`Grid::new`], and [`resume_viability`] still compares it with the caller's.
pub fn load_checkpoint(json: &str) -> Result<ViabilityCheckpoint<f64>, CheckpointFileError> {
    if json.len() > MAX_CHECKPOINT_BYTES {
        return Err(CheckpointFileError::TooLarge);
    }
    let file: CheckpointFile = serde_json::from_str(json).map_err(CheckpointFileError::Json)?;
    if file.version != CHECKPOINT_VERSION {
        return Err(CheckpointFileError::Version {
            found: file.version,
        });
    }
    let grid =
        Grid::new(&file.lower, &file.upper, &file.spacing).map_err(CheckpointFileError::Grid)?;
    let counts = (0..grid.dimension()).map(|axis| grid.axis(axis).3);
    if !counts.eq(file.counts.iter().copied()) {
        return Err(CheckpointFileError::CountMismatch);
    }
    if file.set.len() != grid.cell_count() {
        return Err(CheckpointFileError::MaskLength {
            expected: grid.cell_count(),
            actual: file.set.len(),
        });
    }
    if !(1..=MAX_CHECKPOINT_ACTIONS).contains(&file.actions.len()) {
        return Err(CheckpointFileError::ActionCount {
            actual: file.actions.len(),
        });
    }
    let run = Viability {
        set: file.set,
        updates: file.updates,
        status: file.status,
    };
    Ok(ViabilityCheckpoint {
        grid,
        actions: file.actions,
        run,
    })
}
