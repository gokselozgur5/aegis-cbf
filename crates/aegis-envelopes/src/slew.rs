//! Per-step actuator constraints from signed slew rate limits.

use crate::boxbounds::{validate_limits, BoxBounds, BoxBoundsError};

/// Failure to construct a slew-constrained actuator box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlewError {
    InvalidTimestep,
    ActuatorBounds(BoxBoundsError),
    RateBounds(BoxBoundsError),
    NonFinitePrevious { axis: usize },
    Unrepresentable { axis: usize },
    EmptyIntersection { axis: usize },
}

/// Intersects inclusive actuator limits with the previous command plus signed rates times `dt`.
pub fn intersect<const N: usize, const M: usize>(
    mut lower: [f64; N],
    mut upper: [f64; N],
    previous: [f64; N],
    rate_lower: [f64; N],
    rate_upper: [f64; N],
    dt: f64,
) -> Result<BoxBounds<N, M>, SlewError> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err(SlewError::InvalidTimestep);
    }
    for axis in 0..N {
        validate_limits(axis, lower[axis], upper[axis]).map_err(SlewError::ActuatorBounds)?;
        validate_limits(axis, rate_lower[axis], rate_upper[axis]).map_err(SlewError::RateBounds)?;
        if !previous[axis].is_finite() {
            return Err(SlewError::NonFinitePrevious { axis });
        }
        let reachable_lower = previous[axis] + rate_lower[axis] * dt;
        let reachable_upper = previous[axis] + rate_upper[axis] * dt;
        if !reachable_lower.is_finite() || !reachable_upper.is_finite() {
            return Err(SlewError::Unrepresentable { axis });
        }
        lower[axis] = lower[axis].max(reachable_lower);
        upper[axis] = upper[axis].min(reachable_upper);
        if lower[axis] > upper[axis] {
            return Err(SlewError::EmptyIntersection { axis });
        }
    }
    BoxBounds::new(lower, upper).map_err(SlewError::ActuatorBounds)
}
