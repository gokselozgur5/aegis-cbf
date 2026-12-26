//! Per-step actuator constraints from signed slew rate limits.

use crate::boxbounds::{validate_limits, BoxBounds, BoxBoundsError};

/// Failure to construct a slew-constrained actuator box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlewError {
    /// The timestep is nonfinite or nonpositive.
    InvalidTimestep,
    /// An actuator limit pair is invalid or the result exceeds row capacity.
    ActuatorBounds(BoxBoundsError),
    /// A signed rate limit pair is nonfinite or inverted.
    RateBounds(BoxBoundsError),
    /// The previous command is nonfinite on this axis.
    NonFinitePrevious { axis: usize },
    /// Scaling or translating the rate limits overflowed on this axis.
    Unrepresentable { axis: usize },
    /// The reachable interval and actuator interval are disjoint on this axis.
    EmptyIntersection { axis: usize },
}

/// Intersects inclusive actuator limits with the previous command plus signed rates times `dt`.
///
/// Rate limits are signed command changes per unit time. The previous command
/// may lie outside the actuator limits if the reachable interval overlaps them.
/// A single-point intersection is encoded as a fixed axis and uses no rows.
pub fn intersect<const N: usize, const M: usize>(
    lower: [f64; N],
    upper: [f64; N],
    previous: [f64; N],
    rate_lower: [f64; N],
    rate_upper: [f64; N],
    dt: f64,
) -> Result<BoxBounds<N, M>, SlewError> {
    let (lower, upper) = interval(lower, upper, previous, rate_lower, rate_upper, dt)?;
    BoxBounds::new(lower, upper).map_err(SlewError::ActuatorBounds)
}

fn interval<const N: usize>(
    mut lower: [f64; N],
    mut upper: [f64; N],
    previous: [f64; N],
    rate_lower: [f64; N],
    rate_upper: [f64; N],
    dt: f64,
) -> Result<([f64; N], [f64; N]), SlewError> {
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
    Ok((lower, upper))
}
