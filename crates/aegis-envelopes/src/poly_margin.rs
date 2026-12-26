//! Limiting face of a convex envelope made of keep-in half-spaces.

use crate::planes::{KeepInPlane, PlaneError};

/// The face of a convex envelope nearest to being violated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimitingFace<const N: usize> {
    /// Index of the limiting face; the lowest index wins an exact tie.
    pub face: usize,
    /// Signed Euclidean distance to that face, negative outside it.
    pub distance: f64,
    /// Marks every face whose computed distance equals `distance` exactly.
    pub active: [bool; N],
}

/// Returns the face with the smallest signed Euclidean distance.
///
/// Any face that cannot be evaluated makes the whole call fail. An envelope
/// without faces does not compile.
pub fn limiting_face<const N: usize>(
    faces: &[KeepInPlane; N],
    position: [f64; 3],
) -> Result<LimitingFace<N>, PlaneError> {
    const { assert!(N > 0, "an envelope needs at least one face") };
    let mut distances = [0.0; N];
    let (mut face, mut distance) = (0, f64::INFINITY);
    for (index, (plane, slot)) in faces.iter().zip(&mut distances).enumerate() {
        *slot = plane.signed_distance(position)?;
        if *slot < distance {
            (face, distance) = (index, *slot);
        }
    }
    Ok(LimitingFace {
        face,
        distance,
        active: distances.map(|value| value == distance),
    })
}
