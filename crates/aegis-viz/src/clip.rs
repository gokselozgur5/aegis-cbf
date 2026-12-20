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

fn row_is_nonfinite(row: &HalfSpace) -> bool {
    !row.offset.is_finite() || row.normal.iter().any(|value| !value.is_finite())
}

fn row_is_zero_normal(row: &HalfSpace) -> bool {
    row.normal[0] == 0.0 && row.normal[1] == 0.0 && row.normal[2] == 0.0
}

pub fn clip_halfspaces(halfspaces: &[HalfSpace]) -> Result<ClippedVolume, ClipError> {
    if halfspaces.len() > MAX_HALFSPACES {
        return Err(ClipError::CapacityExceeded);
    }
    if halfspaces.iter().any(row_is_nonfinite) {
        return Err(ClipError::NonFiniteInput);
    }
    if halfspaces.iter().any(row_is_zero_normal) {
        return Err(ClipError::ZeroNormal);
    }

    Ok(ClippedVolume {
        kind: VolumeKind::Unbounded,
        vertices: Vec::new(),
        faces: Vec::new(),
        halfspaces: halfspaces.to_vec(),
    })
}
