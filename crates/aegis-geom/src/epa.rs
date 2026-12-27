//! Penetration depth and normal by expanding a polytope inside `left - right`.

use crate::support::{dot, positive_sqrt};
use crate::{minkowski_support, Polytope, PolytopeError, SupportError, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};

/// Why an expansion ended without a depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpaStop {
    IterationLimit,
    Capacity,
    Stalled,
}

/// Result of a penetration query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EpaOutcome {
    /// Moving `right` by `depth * normal` leaves the shapes touching.
    Penetrating { depth: f64, normal: ColVec<3> },
    /// A negative support value proves the shapes are apart.
    Separated,
    /// The sampled support points span no tetrahedron.
    NoVolume,
    /// If the shapes overlap, `lower <= depth <= upper`, with `upper` along `normal`.
    Unresolved {
        stop: EpaStop,
        lower: f64,
        upper: f64,
        normal: ColVec<3>,
    },
}

/// Failure to evaluate a support mapping or to maintain the polytope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpaError {
    Support(SupportError),
    Polytope(PolytopeError),
}

fn sub(left: &ColVec<3>, right: &ColVec<3>) -> ColVec<3> {
    let ([[a], [b], [c]], [[x], [y], [z]]) = (left.data, right.data);
    Mat {
        data: [[a - x], [b - y], [c - z]],
    }
}

fn cross(left: &ColVec<3>, right: &ColVec<3>) -> ColVec<3> {
    let ([[a], [b], [c]], [[x], [y], [z]]) = (left.data, right.data);
    Mat {
        data: [[b * z - c * y], [c * x - a * z], [a * y - b * x]],
    }
}

/// Sample with the largest score; the first one wins a tie.
fn best(
    samples: &[ColVec<3>; 14],
    score: impl Fn(&ColVec<3>) -> Result<f64, SupportError>,
) -> Result<ColVec<3>, EpaError> {
    let [mut chosen, ..] = *samples;
    let mut most = score(&chosen).map_err(EpaError::Support)?;
    for sample in samples {
        let value = score(sample).map_err(EpaError::Support)?;
        if value > most {
            (chosen, most) = (*sample, value);
        }
    }
    Ok(chosen)
}

/// Four spread support points along the axis and diagonal directions.
fn seed(
    support: impl Fn(&ColVec<3>) -> Result<ColVec<3>, EpaError>,
) -> Result<[ColVec<3>; 4], EpaError> {
    let mut samples = [Mat { data: [[0.0]; 3] }; 14];
    for (index, sample) in samples.iter_mut().enumerate() {
        let direction = if index < 6 {
            let mut axis = [[0.0]; 3];
            if let Some([value]) = axis.get_mut(index / 2) {
                *value = if index % 2 == 0 { 1.0 } else { -1.0 };
            }
            axis
        } else {
            [1, 2, 4].map(|bit| [if (index - 6) & bit == 0 { 1.0 } else { -1.0 }])
        };
        *sample = support(&Mat { data: direction })?;
    }
    let [a, ..] = samples;
    let square = |v: &ColVec<3>| dot(v, v);
    let b = best(&samples, |p| square(&sub(p, &a)))?;
    let edge = sub(&b, &a);
    let c = best(&samples, |p| square(&cross(&edge, &sub(p, &a))))?;
    let normal = cross(&edge, &sub(&c, &a));
    let d = best(&samples, |p| dot(&normal, &sub(p, &a)).map(f64::abs))?;
    Ok([a, b, c, d])
}

/// Distance and normal of the closest face; negative while the origin is outside.
fn closest<const V: usize, const F: usize>(
    body: &Polytope<V, F>,
) -> Result<(f64, ColVec<3>), EpaError> {
    let (mut d, mut normal) = (f64::INFINITY, Mat { data: [[0.0]; 3] });
    for face in body.faces() {
        let [first, ..] = face.vertices;
        let vertex = body.vertices().get(first);
        let vertex = vertex.ok_or(EpaError::Polytope(PolytopeError::VertexCapacity))?;
        let distance = dot(&face.normal, vertex).map_err(EpaError::Support)?;
        if distance < d {
            (d, normal) = (distance, face.normal);
        }
    }
    Ok((d, normal))
}
