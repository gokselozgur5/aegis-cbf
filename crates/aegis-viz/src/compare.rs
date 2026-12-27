use crate::{clip_halfspaces, ClipError, ClippedVolume, HalfSpace};

/// One saved set of constraints; `row_ids[i]` names `rows[i]`.
#[derive(Clone, Copy, Debug)]
pub struct Snapshot<'a> {
    pub row_ids: &'a [u32],
    pub rows: &'a [HalfSpace],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowState {
    Active,
    Inactive,
    Absent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegendEntry {
    pub row_id: u32,
    pub previous: RowState,
    pub current: RowState,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub previous: ClippedVolume,
    pub current: ClippedVolume,
    pub legend: Vec<LegendEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareError {
    RowIds,
    Clip(ClipError),
}

fn clip(snapshot: Snapshot) -> Result<ClippedVolume, CompareError> {
    let ids = snapshot.row_ids;
    let repeated = (1..ids.len()).any(|i| ids[..i].contains(&ids[i]));
    if ids.len() != snapshot.rows.len() || repeated {
        return Err(CompareError::RowIds);
    }
    clip_halfspaces(snapshot.rows).map_err(CompareError::Clip)
}

fn state(snapshot: Snapshot, volume: &ClippedVolume, row_id: u32) -> RowState {
    match snapshot.row_ids.iter().position(|&id| id == row_id) {
        None => RowState::Absent,
        Some(i) if volume.faces.iter().any(|f| f.halfspace_index == i) => RowState::Active,
        Some(_) => RowState::Inactive,
    }
}

/// Clips both snapshots in their input coordinates and matches rows by id.
///
/// The legend lists the previous ids in row order, then the ids found only in
/// the current snapshot. A row is `Active` when it bounds a face. A volume that
/// is not `Bounded` has no faces, so every present row reads `Inactive`.
pub fn compare_snapshots(
    previous: Snapshot,
    current: Snapshot,
) -> Result<Comparison, CompareError> {
    let (before, after) = (clip(previous)?, clip(current)?);
    let added = current.row_ids.iter();
    let added = added.filter(|id| !previous.row_ids.contains(id));
    let legend = previous
        .row_ids
        .iter()
        .chain(added)
        .map(|&row_id| LegendEntry {
            row_id,
            previous: state(previous, &before, row_id),
            current: state(current, &after, row_id),
        });
    Ok(Comparison {
        legend: legend.collect(),
        previous: before,
        current: after,
    })
}
