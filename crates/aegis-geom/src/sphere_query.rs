use crate::support::finite_vec;
use crate::{gjk_distance_with_touching, GjkError, GjkOutcome};
use crate::{Sphere, SupportError, SupportWitnessMap};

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
