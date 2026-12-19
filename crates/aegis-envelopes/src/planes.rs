//! Convex keep-in half-spaces in three dimensions.

/// Failure to construct or evaluate a keep-in plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneError {
    /// A position component is NaN or infinite.
    NonFinitePosition,
    /// The signed margin calculation overflowed.
    NonFiniteMargin,
    /// An input coefficient is NaN or infinite.
    NonFiniteCoefficient,
    /// All three normal components are zero.
    ZeroNormal,
    /// Normalization overflowed or rounded a nonzero coefficient to zero.
    UnrepresentablePlane,
}

/// The half-space defined by an outward normal and an upper offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeepInPlane {
    outward: [f64; 3],
    offset: f64,
}

impl KeepInPlane {
    /// Constructs the half-space `outward · position <= offset`.
    ///
    /// Divides both sides by the infinity norm of the outward normal.
    pub fn new(outward: [f64; 3], offset: f64) -> Result<Self, PlaneError> {
        if !offset.is_finite() || outward.iter().any(|value| !value.is_finite()) {
            return Err(PlaneError::NonFiniteCoefficient);
        }
        let scale = outward.iter().map(|value| value.abs()).fold(0.0, f64::max);
        if scale == 0.0 {
            return Err(PlaneError::ZeroNormal);
        }

        let normalized = outward.map(|value| value / scale);
        let normalized_offset = offset / scale;
        let lost = |(scaled, original)| scaled == 0.0 && original != 0.0;
        if !normalized_offset.is_finite()
            || lost((normalized_offset, offset))
            || normalized.into_iter().zip(outward).any(lost)
        {
            return Err(PlaneError::UnrepresentablePlane);
        }

        Ok(Self {
            outward: normalized,
            offset: normalized_offset,
        })
    }

    /// Returns the signed margin `offset - outward · position`.
    ///
    /// The margin is positive inside and zero on the boundary. Its scale
    /// follows the infinity-normalized coefficients.
    pub fn signed_margin(&self, position: [f64; 3]) -> Result<f64, PlaneError> {
        if position.iter().any(|value| !value.is_finite()) {
            return Err(PlaneError::NonFinitePosition);
        }
        let projection = self
            .outward
            .into_iter()
            .zip(position)
            .map(|(n, x)| n * x)
            .sum::<f64>();
        let margin = self.offset - projection;
        if !margin.is_finite() {
            return Err(PlaneError::NonFiniteMargin);
        }
        Ok(margin)
    }
}
