pub const MAX_HALFSPACES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HalfSpace {
    pub normal: [f64; 3],
    pub offset: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeKind {
    Bounded,
    Empty,
    Degenerate,
    Unbounded,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub halfspace_index: usize,
    pub vertex_indices: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClippedVolume {
    pub kind: VolumeKind,
    pub vertices: Vec<[f64; 3]>,
    pub faces: Vec<Face>,
    pub halfspaces: Vec<HalfSpace>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipError {
    NonFiniteInput,
    ZeroNormal,
    CapacityExceeded,
}
