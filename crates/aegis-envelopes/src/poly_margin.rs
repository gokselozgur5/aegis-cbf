//! Limiting face of a convex envelope made of keep-in half-spaces.

use crate::planes::{KeepInPlane, PlaneError};

/// The face of a convex envelope nearest to being violated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimitingFace<const N: usize> {
    /// Lowest index among the active faces.
    pub face: usize,
    /// Smallest signed Euclidean distance over all faces, negative outside.
    ///
    /// The distance of `face` can exceed it by up to the tie tolerance.
    pub distance: f64,
    /// Marks every face within the tie tolerance of `distance`.
    pub active: [bool; N],
}

/// Returns the face with the smallest signed Euclidean distance.
///
/// Only faces whose computed distance equals the smallest one exactly are
/// active. This is [`limiting_face_within`] with a tolerance of `0.0`.
///
/// Any face that cannot be evaluated makes the whole call fail. An envelope
/// without faces does not compile.
pub fn limiting_face<const N: usize>(
    faces: &[KeepInPlane; N],
    position: [f64; 3],
) -> Result<LimitingFace<N>, PlaneError> {
    limiting_face_within(faces, position, 0.0)
}

/// Returns the limiting face, treating near-equal distances as tied.
///
/// A face is active when its distance exceeds the smallest one by at most
/// `tolerance`, in distance units. The tolerance must be finite and not
/// negative; it is checked before any face is evaluated. Otherwise this
/// fails as [`limiting_face`] does.
pub fn limiting_face_within<const N: usize>(
    faces: &[KeepInPlane; N],
    position: [f64; 3],
    tolerance: f64,
) -> Result<LimitingFace<N>, PlaneError> {
    const { assert!(N > 0, "an envelope needs at least one face") };
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(PlaneError::InvalidTolerance);
    }
    let mut distances = [0.0; N];
    let mut distance = f64::INFINITY;
    for (plane, slot) in faces.iter().zip(&mut distances) {
        *slot = plane.signed_distance(position)?;
        if *slot < distance {
            distance = *slot;
        }
    }
    let active = distances.map(|value| value - distance <= tolerance);
    // The face holding the minimum is always active, so one is found.
    let face = active.iter().position(|&flag| flag).unwrap_or(0);
    Ok(LimitingFace {
        face,
        distance,
        active,
    })
}
