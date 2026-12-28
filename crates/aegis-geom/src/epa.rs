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
    // Squared cross products of tiny edges underflow, so select on samples scaled
    // up by a power of two, which is exact to apply and to undo.
    let values = samples.iter().flat_map(|sample| sample.data);
    let largest = values.fold(0.0_f64, |most, [value]| most.max(value.abs()));
    let factor = if largest > 0.0 && largest < 1.0 {
        f64::from_bits((2046 - (largest.to_bits() >> 52)) << 52)
    } else {
        1.0
    };
    for sample in &mut samples {
        sample.data = sample.data.map(|[value]| [value * factor]);
    }
    let [a, ..] = samples;
    let square = |v: &ColVec<3>| dot(v, v);
    let b = best(&samples, |p| square(&sub(p, &a)))?;
    let edge = sub(&b, &a);
    let c = best(&samples, |p| square(&cross(&edge, &sub(p, &a))))?;
    let normal = cross(&edge, &sub(&c, &a));
    let d = best(&samples, |p| dot(&normal, &sub(p, &a)).map(f64::abs))?;
    Ok([a, b, c, d].map(|point| Mat {
        data: point.data.map(|[value]| [value / factor]),
    }))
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

/// Depth and normal by which `right` must move to leave `left`.
///
/// Curved shapes may run out of 64 vertices before the bounds meet and then end
/// as [`EpaOutcome::Unresolved`], so callers handle both that and
/// [`EpaOutcome::Penetrating`].
pub fn epa_penetration<const V: usize, const F: usize, L, R>(
    left: &L,
    right: &R,
    max_iter: usize,
) -> Result<EpaOutcome, EpaError>
where
    L: SupportWitnessMap,
    R: SupportWitnessMap,
{
    let support = |direction: &ColVec<3>| {
        let pair = minkowski_support(left, right, direction).map_err(EpaError::Support)?;
        Ok(pair.difference)
    };
    let mut body = match Polytope::<V, F>::from_tetrahedron(seed(support)?) {
        Ok(body) => body,
        Err(PolytopeError::DegenerateFace) => return Ok(EpaOutcome::NoVolume),
        Err(error) => return Err(EpaError::Polytope(error)),
    };
    let (mut upper, mut best_normal) = (f64::INFINITY, Mat { data: [[0.0]; 3] });
    let mut step = 0;
    loop {
        let (d, normal) = closest(&body)?;
        let w = support(&normal)?;
        let h = dot(&normal, &w).map_err(EpaError::Support)?;
        if h < 0.0 {
            return Ok(EpaOutcome::Separated);
        }
        if h < upper {
            (upper, best_normal) = (h, normal);
        }
        let squared = dot(&w, &w).map_err(EpaError::Support)?;
        // The square of a tiny length underflows, so use the largest component there.
        let size = if squared < f64::MIN_POSITIVE {
            w.data
                .iter()
                .fold(0.0_f64, |most, [value]| most.max(value.abs()))
        } else {
            positive_sqrt(squared)
        };
        if h - d <= 1e-9 * size.max(d.abs()) {
            return Ok(EpaOutcome::Penetrating { depth: h, normal });
        }
        let stop = if step == max_iter {
            EpaStop::IterationLimit
        } else {
            match body.expand(w) {
                Ok(()) => {
                    step += 1;
                    continue;
                }
                Err(PolytopeError::VertexCapacity | PolytopeError::FaceCapacity) => {
                    EpaStop::Capacity
                }
                Err(
                    PolytopeError::InconsistentSurface
                    | PolytopeError::PointNotOutside
                    | PolytopeError::DegenerateFace,
                ) => EpaStop::Stalled,
                Err(error) => return Err(EpaError::Polytope(error)),
            }
        };
        return Ok(EpaOutcome::Unresolved {
            stop,
            lower: d.max(0.0),
            upper,
            normal: best_normal,
        });
    }
}
