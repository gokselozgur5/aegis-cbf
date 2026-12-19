//! Collision-cone evaluation for synthetic constant-velocity point masses.

/// Invalid input or an unrepresentable result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConeError {
    /// A position, velocity, or radius input is NaN or infinite.
    NonFiniteInput,
    /// The combined radius is negative.
    NegativeRadius,
    /// An intermediate or output exceeded the supported floating-point range.
    Unrepresentable,
}

/// Degeneracy of the initial relative trajectory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConeStatus {
    /// The points are distinct and have nonzero relative velocity.
    Moving,
    /// The points are distinct and have zero relative velocity.
    Stationary,
    /// The points start at the same position, with any relative velocity.
    Coincident,
}

/// Closest approach over all nonnegative times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConeEvaluation {
    /// Initial trajectory status.
    pub status: ConeStatus,
    /// Earliest time attaining the minimum separation.
    pub time: f64,
    /// Squared separation at the closest approach.
    pub distance_squared: f64,
    /// Minimum squared separation minus squared combined radius.
    ///
    /// Positive means clearance, zero means contact, and negative means overlap.
    pub margin: f64,
}

/// Evaluates the trajectory `position + time * velocity` for nonnegative time.
/// Use the same pair ordering and a nonnegative combined radius.
pub fn evaluate(
    position: [f64; 3],
    velocity: [f64; 3],
    radius: f64,
) -> Result<ConeEvaluation, ConeError> {
    if !radius.is_finite() || position.iter().chain(&velocity).any(|x| !x.is_finite()) {
        return Err(ConeError::NonFiniteInput);
    }
    if radius < 0.0 {
        return Err(ConeError::NegativeRadius);
    }
    let scale = velocity.into_iter().map(f64::abs).fold(0.0, f64::max);
    let status = match (position == [0.0; 3], scale == 0.0) {
        (true, _) => ConeStatus::Coincident,
        (false, true) => ConeStatus::Stationary,
        (false, false) => ConeStatus::Moving,
    };
    let divisor = if scale == 0.0 { 1.0 } else { scale };
    let [u, v, w] = velocity.map(|x| x / divisor);
    let [x, y, z] = position;
    let projection = x * u + y * v + z * w;
    let squared = |v: [f64; 3]| v.into_iter().map(|x| x * x).sum::<f64>();
    let (time, distance_vector, divisor_squared) = if projection < 0.0 {
        let speed_squared = squared([u, v, w]);
        let cross = [y * w - z * v, z * u - x * w, x * v - y * u];
        (
            (-projection / speed_squared) / divisor,
            cross,
            speed_squared,
        )
    } else {
        (0.0, position, 1.0)
    };
    let distance_squared = squared(distance_vector) / divisor_squared;
    let radius_squared = radius * radius;
    let margin = distance_squared - radius_squared;
    if !projection.is_finite()
        || !time.is_finite()
        || !margin.is_finite()
        || (projection < 0.0 && time == 0.0)
        || (distance_vector != [0.0; 3] && distance_squared == 0.0)
        || (radius != 0.0 && radius_squared == 0.0)
    {
        return Err(ConeError::Unrepresentable);
    }
    Ok(ConeEvaluation {
        status,
        time,
        distance_squared,
        margin,
    })
}
