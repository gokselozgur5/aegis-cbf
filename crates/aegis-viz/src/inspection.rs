use crate::{clip_halfspaces, ClipError, ClippedVolume, Frame, HalfSpace, Overlay, VolumeKind};

/// The view parameters of an inspection, recorded as given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
}

/// The visible geometry of one replay time.
#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    /// The time of the chosen frame, not the requested one.
    pub time: f64,
    pub view: View,
    pub row_ids: Vec<u32>,
    pub volume: ClippedVolume,
    /// Minimum and maximum corner, for a bounded volume only.
    pub bounds: Option<[[f64; 3]; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectError {
    /// The time or a view component is not finite.
    NonFinite,
    /// No retained frame is at or before the requested time.
    NoFrame,
    Clip(ClipError),
}
