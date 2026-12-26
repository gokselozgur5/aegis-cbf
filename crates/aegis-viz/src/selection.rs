use crate::{ClippedVolume, Face};

/// An active face remembered by the caller's identifier for its source row.
///
/// `row_ids` is parallel to `ClippedVolume::halfspaces`.
/// Identifiers must be unique; a repeated one selects nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    row_id: u32,
}

fn face_row_id(volume: &ClippedVolume, row_ids: &[u32], face: &Face) -> Option<u32> {
    if row_ids.len() != volume.halfspaces.len() || face.vertex_indices.len() < 3 {
        return None;
    }
    let row_id = *row_ids.get(face.halfspace_index)?;
    let copies = row_ids.iter().filter(|id| **id == row_id).count();
    (copies == 1).then_some(row_id)
}

impl Selection {
    /// Selects the face at `face_position` in `volume.faces`.
    pub fn select(volume: &ClippedVolume, row_ids: &[u32], face_position: usize) -> Option<Self> {
        let face = volume.faces.get(face_position)?;
        let row_id = face_row_id(volume, row_ids, face)?;
        Some(Self { row_id })
    }

    pub fn row_id(&self) -> u32 {
        self.row_id
    }

    /// Keeps the selection only while its row still bounds a face of `volume`.
    pub fn refresh(&self, volume: &ClippedVolume, row_ids: &[u32]) -> Option<Self> {
        let mut faces = volume.faces.iter();
        faces
            .any(|face| face_row_id(volume, row_ids, face) == Some(self.row_id))
            .then_some(*self)
    }
}
