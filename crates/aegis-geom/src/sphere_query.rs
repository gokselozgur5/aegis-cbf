use crate::support::finite_vec;
use crate::{gjk_distance_with_touching, GjkError, GjkOutcome};
use crate::{Sphere, SupportError, SupportWitnessMap};

/// Computes the distance between a sphere and a convex shape from a query of
/// the sphere center against `other`, minus the radius.
///
/// `left` lies on the sphere and `right` on `other`. A gap at or below
/// `touching`, an overlap and a center inside `other` are reported as
/// [`GjkOutcome::Touching`]. For an overlap, `left` is the point of the sphere
/// farthest along the line from the center through `right`.
///
/// A unit sphere at (1.25, 1.5, 0.5) or at (0.0, 2.5, 0.0) next to a unit box
/// at the origin is separated here, where [`gjk_distance`](crate::gjk_distance)
/// ends as [`GjkOutcome::Unresolved`]. Far from the origin the distance has the
/// rounding error that the documentation of `gjk_distance` states.
///
/// # Errors
///
/// A non-finite center or radius returns [`SupportError::NonFiniteInput`] and a
/// negative radius returns [`SupportError::EmptyShape`], both inside
/// [`GjkError::Support`]. A negative or non-finite `touching` returns
/// [`GjkError::InvalidTouching`]. Errors of the center query are passed on.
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
    let outcome = gjk_distance_with_touching(&core, other, max_iter, touching)?;
    let GjkOutcome::Separated {
        distance, right, ..
    } = outcome
    else {
        return Ok(outcome);
    };
    let mut left = center;
    for ([coordinate], [toward]) in left.data.iter_mut().zip(right.data) {
        *coordinate += (toward - *coordinate) * (radius / distance);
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
