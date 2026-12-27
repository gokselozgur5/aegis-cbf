use crate::support::finite_vec;
use crate::{gjk_distance_with_touching, GjkError, GjkOutcome};
use crate::{Sphere, SupportError, SupportWitnessMap};

/// Computes the distance between a sphere and a convex shape from a query of
/// the sphere center against `other`, minus the radius.
///
/// A gap at or below `touching`, an overlap and a center inside `other` are
/// reported as [`GjkOutcome::Touching`].
///
/// `right` lies on `other`, and `left` lies on the sphere except in the case
/// below. For an overlap, `left` is the point of the sphere farthest along the
/// line from the center through `right`. When the center is inside `other` or
/// within `touching` of it, or when it is within the radius plus `touching` and
/// its exact distance is not available, `left` is the center up to rounding,
/// and `right` is a point of `other` that need not be the nearest one.
///
/// A unit sphere at (1.25, 1.5, 0.5) or at (0.0, 2.5, 0.0) next to a unit box
/// at the origin is separated here, where [`gjk_distance`](crate::gjk_distance)
/// ends as [`GjkOutcome::Unresolved`]. The error bounds that the documentation
/// of `gjk_distance` states apply to the distance from the center, which is the
/// gap plus the radius.
///
/// A separated pair can still end as [`GjkOutcome::Unresolved`] when the center
/// is close to `other`, which happens for small spheres. For a unit box this is
/// common at center distances of 1e-7 and below. Next to an edge of a rotated
/// unit box it was about 2 percent of the positions at center distances from
/// 1e-6 to 1e-4, and none of 4000 at 1e-2. More iterations do not help.
///
/// The center query runs a second time when it ends without a distance, so up
/// to twice `max_iter` support points are requested beyond the two initial ones.
///
/// # Errors
///
/// A non-finite center or radius returns [`SupportError::NonFiniteInput`] and a
/// negative radius returns [`SupportError::EmptyShape`], both inside
/// [`GjkError::Support`]. A negative or non-finite `touching` returns
/// [`GjkError::InvalidTouching`]. A `left` witness that overflows, which takes a
/// radius next to `f64::MAX`, returns [`SupportError::NonFiniteResult`] inside
/// [`GjkError::Support`]. Errors of the center query are passed on.
pub fn sphere_distance<S>(
    sphere: &Sphere,
    other: &S,
    max_iter: usize,
    touching: f64,
) -> Result<GjkOutcome, GjkError>
where
    S: SupportWitnessMap,
{
    let Sphere { center, radius } = *sphere;
    // The center query never sees the radius, so it is checked here.
    if !radius.is_finite() || !finite_vec(&center) {
        return Err(GjkError::Support(SupportError::NonFiniteInput));
    }
    if radius < 0.0 {
        return Err(GjkError::Support(SupportError::EmptyShape));
    }
    let core = Sphere {
        center,
        radius: 0.0,
    };
    let mut outcome = gjk_distance_with_touching(&core, other, max_iter, touching)?;
    // A center within `radius + touching` of `other` is contact or overlap, even
    // where its exact distance is not available.
    if matches!(outcome, GjkOutcome::Unresolved(_)) && radius > 0.0 {
        let reach = (radius + touching).min(f64::MAX);
        outcome = gjk_distance_with_touching(&core, other, max_iter, reach)?;
    }
    let GjkOutcome::Separated {
        distance, right, ..
    } = outcome
    else {
        return Ok(outcome);
    };
    let mut left = center;
    for ([coordinate], [toward]) in left.data.iter_mut().zip(right.data) {
        *coordinate += (toward - *coordinate) / distance * radius;
    }
    if !finite_vec(&left) {
        return Err(GjkError::Support(SupportError::NonFiniteResult));
    }
    let gap = distance - radius;
    Ok(if gap <= touching {
        GjkOutcome::Touching { left, right }
    } else {
        GjkOutcome::Separated {
            distance: gap,
            left,
            right,
        }
    })
}
