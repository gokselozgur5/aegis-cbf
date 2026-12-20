#![forbid(unsafe_code)]

mod clip;

pub use clip::{
    clip_halfspaces, ClipError, ClippedVolume, Face, HalfSpace, VolumeKind, MAX_HALFSPACES,
};
