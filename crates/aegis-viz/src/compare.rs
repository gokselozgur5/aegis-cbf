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
