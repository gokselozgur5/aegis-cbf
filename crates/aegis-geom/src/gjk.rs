use crate::support::{dot, positive_sqrt, require_direction, SupportError};
use crate::witness::{minkowski_support, MinkowskiSupport, SupportWitnessMap};
use crate::{reduce_simplex, ClosestFeature, Simplex, SimplexError};
use aegis_linalg::{ColVec, Mat};

/// Default length at or below which a separation is reported as touching.
const TOUCHING_DISTANCE: f64 = 1e-9;
/// Relative support gap at which the closest point is accepted.
const RELATIVE_GAP: f64 = 1e-12;
/// Support gap attributed to rounding, per squared length of the support point,
/// and per closest length times distance of the source points from the origin.
const ROUNDING_GAP: f64 = 8.0 * f64::EPSILON;
/// Relative support gap accepted once the closest point stops improving.
const STALLED_GAP: f64 = 1e-9;
/// Largest share of the squared length the support gap may ever take.
const MAX_GAP_SHARE: f64 = 1e-3;

/// Reason a query ended without an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GjkStop {
    /// The caller's iteration bound was reached.
    IterationLimit,
    /// A support point repeated before the distance converged.
    DuplicateSupport,
}

/// Result of a bounded separating-distance query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GjkOutcome {
    /// The shapes are apart, with one closest point on each.
    Separated {
        distance: f64,
        left: ColVec<3>,
        right: ColVec<3>,
    },
    /// The separation is zero within the touching threshold, which is 1e-9 for
    /// [`gjk_distance`] and the caller's value for
    /// [`gjk_distance_with_touching`]. Overlapping shapes also end here
    /// because penetration depth is not computed, provided the threshold is
    /// above the rounding error, about 1e-15 times the shape size. Below it,
    /// contact and overlap can end as `Unresolved`. On curved shapes,
    /// contact and overlaps shallower than about 1e-5 times the size can also
    /// end as `Unresolved` when the threshold is smaller than that. Contact of
    /// a unit sphere with an edge of an axis aligned unit box does so for about
    /// 2 percent of the positions at a threshold of 3e-9, and about 0.8 percent
    /// with the box rotated. More iterations do not help.
    /// The witnesses of a grazing contact on curved shapes are accurate to
    /// about 1e-5.
    Touching { left: ColVec<3>, right: ColVec<3> },
    /// No distance is available. Gaps below about 1e-6 between shapes of unit
    /// size can end here. Rotated unit boxes can also do so far above that: at
    /// gaps of 1e-4 and 1e-5, and up to at least 0.1, mostly when two faces are
    /// nearly parallel. Some nearly aligned box pairs reach an iteration bound
    /// even at a gap of 10. Curved shapes reach one well above 1e-6 too: of
    /// 2000 unit sphere pairs per gap, about 15 at a gap of 1e-3 and about 140
    /// at 1e-5 need more than 64 iterations, and all resolve with 128. A sphere
    /// of radius 0.4 nearest to an edge of a box with half extents 0.5, 1.0
    /// and 0.75 ended here at 64 iterations in none of 4000 sampled queries,
    /// with the box axis aligned or rotated, at each gap of 0.1, 0.01 and
    /// 0.001. Nearest to a corner of that box at a gap of 0.001,
    /// about 7 percent of such queries need more than 64 iterations, and the
    /// sampled pairs resolve with 128.
    /// A unit sphere nearest to an edge of an axis aligned unit box ends here
    /// for most positions at each of the gaps 0.5, 0.25, 0.1, 0.01 and 0.001
    /// when its center lies on the plane of the box face at z = 0.5, so that
    /// the nearest point is the end of the edge. At a gap of 1e-5 it ended here
    /// at under a tenth of the positions. On the plane of the face at z = -0.5
    /// it ended here at none of 999 positions per gap. A unit
    /// sphere centered over a face of a unit box can end here too: over the
    /// face at y = 0.5 it did so at about 45 percent of 400 gaps from 0.01 to
    /// 4, and over the face at x = 0.5 at none. More iterations do not help in
    /// either case, and [`gjk_distance_bound`] still gives a tight interval
    /// for such pairs.
    Unresolved(GjkStop),
}

/// Certified interval around the separating distance of a bounded query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DistanceBound {
    /// The lower bound is positive, so the shapes are apart.
    Separated { lower: f64, upper: f64 },
    /// The interval starts at zero: separation, contact and overlap are not
    /// told apart.
    Unresolved { lower: f64, upper: f64 },
}

impl DistanceBound {
    /// Distance that the shapes are at least apart.
    pub fn lower(&self) -> f64 {
        match *self {
            Self::Separated { lower, .. } | Self::Unresolved { lower, .. } => lower,
        }
    }

    /// Distance that the shapes are at most apart.
    pub fn upper(&self) -> f64 {
        match *self {
            Self::Separated { upper, .. } | Self::Unresolved { upper, .. } => upper,
        }
    }
}

/// Invalid input or arithmetic failure during a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GjkError {
    /// A support mapping failed.
    Support(SupportError),
    /// The simplex reduction failed.
    Simplex(SimplexError),
    /// The touching threshold is negative or not finite.
    InvalidTouching,
}

/// Live simplex vertices with the source points that produced them.
struct Vertices {
    items: [MinkowskiSupport; 4],
    count: usize,
}

impl Vertices {
    fn contains(&self, vertex: &MinkowskiSupport) -> bool {
        self.items[..self.count]
            .iter()
            .any(|item| item.difference == vertex.difference)
    }

    fn push(&mut self, vertex: MinkowskiSupport) {
        self.items[self.count] = vertex;
        self.count += 1;
    }

    fn reduce(&self) -> Result<ClosestFeature, GjkError> {
        reduce_simplex(&Simplex {
            points: self.items.map(|item| item.difference),
            count: self.count,
        })
        .map_err(GjkError::Simplex)
    }

    /// Drops zero-weight vertices and returns both weighted witness points.
    fn retain(&mut self, weights: &[f64; 4]) -> (ColVec<3>, ColVec<3>) {
        let mut left = Mat { data: [[0.0]; 3] };
        let mut right = Mat { data: [[0.0]; 3] };
        let mut kept = 0;
        for (index, &weight) in weights.iter().enumerate().take(self.count) {
            if weight > 0.0 {
                let item = self.items[index];
                for axis in 0..3 {
                    left.data[axis][0] += weight * item.left.point.data[axis][0];
                    right.data[axis][0] += weight * item.right.point.data[axis][0];
                }
                self.items[kept] = item;
                kept += 1;
            }
        }
        self.count = kept;
        (left, right)
    }
}

/// Computes the separating distance and witnesses of two convex shapes.
///
/// At most `max_iter` support points are requested after the initial one.
///
/// The touching threshold is fixed at 1e-9, so for curved shapes of unit size
/// a contact, or an overlap shallower than about 1e-5, can end as
/// [`GjkOutcome::Unresolved`] instead of [`GjkOutcome::Touching`].
///
/// A separated distance is an upper bound up to coordinate rounding, and its
/// error grows with the distance from the origin. With the same offset on
/// every axis, it can exceed the true distance by about 4.4e-15 times that
/// offset, which is the unsafe side for a safety margin. Callers that work far
/// from the origin should query in a local frame, or use the lower end of
/// [`gjk_distance_bound`], whose interval allows for this error.
///
/// A query whose closest point stops improving is accepted once its support gap
/// is at most 1e-9 of the squared distance, so the distance can exceed the true
/// one by up to 1e-9 times the distance. Neither bound covers the other: below
/// a distance of about 4.4e-6 times the offset, the rounding error above is the
/// larger one. Unit boxes with nearly parallel faces at a gap of 10 gave 8.8e-9
/// too much in one argument order and the exact distance in the other. The
/// lower end of [`gjk_distance_bound`] stays at or below the true distance.
///
/// At small gaps the distance can also exceed the true one by about 1.8e-15
/// times the squared size of the shapes, divided by the distance, and by at
/// most 1e-3 of the distance. A sphere of radius 1.25 next to an edge of a
/// unit box at a gap of 9.5e-7 gave 2.2e-10 too much.
pub fn gjk_distance<L, R>(left: &L, right: &R, max_iter: usize) -> Result<GjkOutcome, GjkError>
where
    L: SupportWitnessMap,
    R: SupportWitnessMap,
{
    gjk_distance_with_touching(left, right, max_iter, TOUCHING_DISTANCE)
}

/// Like [`gjk_distance`], with a caller-supplied touching threshold.
///
/// `touching` is a length in the unit of the shapes. A separation at or below
/// it is reported as [`GjkOutcome::Touching`].
///
/// A threshold below the rounding error of the shape size, about 1e-15 times
/// the size, can leave contact and overlap as [`GjkOutcome::Unresolved`].
/// A threshold of 0.0 is valid but falls under this limit.
/// On curved shapes, contact and overlaps shallower than about 1e-5 times the
/// size can end as `Unresolved` however large `max_iter` is. No such case was
/// found with a threshold of 1e-5 times the size.
///
/// # Errors
///
/// A negative or non-finite `touching` returns [`GjkError::InvalidTouching`]
/// before any support point is requested.
pub fn gjk_distance_with_touching<L, R>(
    left: &L,
    right: &R,
    max_iter: usize,
    touching: f64,
) -> Result<GjkOutcome, GjkError>
where
    L: SupportWitnessMap,
    R: SupportWitnessMap,
{
    let along_x = Mat {
        data: [[1.0], [0.0], [0.0]],
    };
    query_from(left, right, max_iter, touching, along_x)
}

/// The touching query with `start` as its first search direction.
fn query_from<L, R>(
    left: &L,
    right: &R,
    max_iter: usize,
    touching: f64,
    start: ColVec<3>,
) -> Result<GjkOutcome, GjkError>
where
    L: SupportWitnessMap,
    R: SupportWitnessMap,
{
    if !touching.is_finite() || touching < 0.0 {
        return Err(GjkError::InvalidTouching);
    }
    let support = |direction: &ColVec<3>| {
        minkowski_support(left, right, direction).map_err(GjkError::Support)
    };
    let first = support(&start)?;
    let mut vertices = Vertices {
        items: [first; 4],
        count: 1,
    };
    let mut previous_sq = f64::INFINITY;
    for _ in 0..max_iter {
        let feature = vertices.reduce()?;
        let (on_left, on_right) = vertices.retain(&feature.weights);
        let closest = feature.point;
        let length_sq = dot(&closest, &closest).map_err(GjkError::Support)?;
        // Four retained vertices enclose the origin.
        if vertices.count == 4 || length_sq <= touching * touching {
            return Ok(GjkOutcome::Touching {
                left: on_left,
                right: on_right,
            });
        }
        let next = support(&Mat {
            data: closest.data.map(|[value]| [-value]),
        })?;
        let reach = dot(&closest, &next.difference).map_err(GjkError::Support)?;
        let size_sq = dot(&next.difference, &next.difference).map_err(GjkError::Support)?;
        // Source coordinates far from the origin round coarser than their difference.
        let (on_a, on_b) = (&next.left.point, &next.right.point);
        let source_sq = dot(on_a, on_a).map_err(GjkError::Support)?
            + dot(on_b, on_b).map_err(GjkError::Support)?;
        let shifted = positive_sqrt(length_sq) * positive_sqrt(source_sq);
        // The cap keeps a separating plane close behind every accepted distance.
        let tolerance = (RELATIVE_GAP * length_sq + ROUNDING_GAP * (size_sq + shifted))
            .min(MAX_GAP_SHARE * length_sq);
        // A query that stopped closing in is accepted if the support gap,
        // which bounds the distance error, is already small.
        let stalled = length_sq >= previous_sq;
        previous_sq = length_sq;
        let gap = length_sq - reach;
        if gap <= tolerance || (stalled && gap <= STALLED_GAP * length_sq) {
            return Ok(GjkOutcome::Separated {
                distance: positive_sqrt(length_sq),
                left: on_left,
                right: on_right,
            });
        }
        if vertices.contains(&next) {
            return Ok(GjkOutcome::Unresolved(GjkStop::DuplicateSupport));
        }
        vertices.push(next);
    }
    Ok(GjkOutcome::Unresolved(GjkStop::IterationLimit))
}

/// Warm start state of repeated distance queries: the last separating direction.
#[derive(Clone, Copy, Debug, Default)]
pub struct GjkCache {
    entry: Option<(u64, u64, ColVec<3>)>,
}

impl GjkCache {
    /// Like [`gjk_distance_with_touching`], starting from the direction of the
    /// last separated result for the same `left` and `right` identities.
    ///
    /// The identities are chosen by the caller. The direction changes speed
    /// only, so a shape may move under the same identity. A warm result other
    /// than [`GjkOutcome::Separated`] is replaced by the cold one, so a warm
    /// touching or unresolved pair costs up to two queries.
    ///
    /// # Errors
    ///
    /// Those of [`gjk_distance_with_touching`]. They clear the cache.
    pub fn distance<L, R>(
        &mut self,
        left: (u64, &L),
        right: (u64, &R),
        max_iter: usize,
        touching: f64,
    ) -> Result<GjkOutcome, GjkError>
    where
        L: SupportWitnessMap,
        R: SupportWitnessMap,
    {
        let warm = match self.entry {
            Some((a, b, start)) if a == left.0 && b == right.0 => {
                Some(query_from(left.1, right.1, max_iter, touching, start))
            }
            _ => None,
        };
        let result = match warm {
            Some(Ok(outcome @ GjkOutcome::Separated { .. })) => Ok(outcome),
            _ => gjk_distance_with_touching(left.1, right.1, max_iter, touching),
        };
        self.entry = match result {
            Ok(GjkOutcome::Separated {
                left: from,
                right: to,
                ..
            }) => direction(&from, &to).map(|start| (left.0, right.0, start)),
            _ => None,
        };
        result
    }
}

/// Vector from `from` to `to`, when it can start a search.
fn direction(from: &ColVec<3>, to: &ColVec<3>) -> Option<ColVec<3>> {
    let mut towards = *to;
    for ([value], [origin]) in towards.data.iter_mut().zip(&from.data) {
        *value -= origin;
    }
    require_direction(&towards).ok().map(|()| towards)
}

/// Rounding allowance of a bound, per unit of the shapes' size, measured from
/// the origin.
const BOUND_ROUNDING: f64 = 16.0 * f64::EPSILON;

fn norm(vector: &ColVec<3>) -> Result<f64, GjkError> {
    Ok(positive_sqrt(
        dot(vector, vector).map_err(GjkError::Support)?,
    ))
}

/// Bounds the separating distance after at most `max_iter` support points
/// beyond the initial one.
///
/// The upper bound is the length of the closest simplex point. The lower bound
/// is the best support gap: the closest point dotted with the newest support,
/// divided by that length. Both are widened by a rounding allowance that
/// grows with the size of the shapes and their distance from the origin. It
/// takes six fixed support requests, made in addition to the initial one and
/// `max_iter`.
pub fn gjk_distance_bound<L, R>(
    left: &L,
    right: &R,
    max_iter: usize,
) -> Result<DistanceBound, GjkError>
where
    L: SupportWitnessMap,
    R: SupportWitnessMap,
{
    let support = |direction: &ColVec<3>| {
        minkowski_support(left, right, direction).map_err(GjkError::Support)
    };
    let first = support(&Mat {
        data: [[1.0], [0.0], [0.0]],
    })?;
    let mut vertices = Vertices {
        items: [first; 4],
        count: 1,
    };
    let mut size = 0.0_f64;
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let mut direction = Mat { data: [[0.0]; 3] };
            direction.data[axis][0] = sign;
            let probe = support(&direction)?;
            size = size.max(norm(&probe.left.point)? + norm(&probe.right.point)?);
        }
    }
    let margin = BOUND_ROUNDING * size;
    let (mut lower, mut upper) = (0.0_f64, f64::INFINITY);
    for iteration in 0..=max_iter {
        let feature = vertices.reduce()?;
        vertices.retain(&feature.weights);
        let closest = feature.point;
        let length = norm(&closest)?;
        upper = upper.min(length + margin);
        // Four retained vertices enclose the origin.
        if iteration == max_iter || vertices.count == 4 || length <= TOUCHING_DISTANCE {
            break;
        }
        let next = support(&Mat {
            data: closest.data.map(|[value]| [-value]),
        })?;
        let reach = dot(&closest, &next.difference).map_err(GjkError::Support)?;
        lower = lower.max(reach / length - margin);
        let converged = length - reach / length <= RELATIVE_GAP * length;
        if converged || vertices.contains(&next) {
            break;
        }
        vertices.push(next);
    }
    Ok(if lower > 0.0 {
        DistanceBound::Separated { lower, upper }
    } else {
        DistanceBound::Unresolved { lower, upper }
    })
}
