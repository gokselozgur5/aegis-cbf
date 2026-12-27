#![forbid(unsafe_code)]

mod clip;

pub use clip::{
    clip_halfspaces, ClipError, ClippedVolume, Face, HalfSpace, VolumeKind, MAX_HALFSPACES,
};

mod slice;

pub use slice::{slice_plane, PlaneSlice};

mod selection;

pub use selection::Selection;

mod overlay;

pub use overlay::{Frame, Overlay};

mod inspection;

pub use inspection::{inspect, InspectError, Inspection, View};

mod compare;

pub use compare::{compare_snapshots, CompareError, Comparison, LegendEntry, RowState, Snapshot};
