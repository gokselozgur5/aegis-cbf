//! Convex keep-in half-spaces in three dimensions.

use aegis_linalg::{ColVec, Mat};

/// Failure to construct or evaluate a keep-in plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneError {
    /// A position component is NaN or infinite.
    NonFinitePosition,
    /// The signed margin calculation overflowed.
    NonFiniteMargin,
    /// A nonzero projection term rounded to zero.
    UnrepresentableMargin,
    /// An input coefficient is NaN or infinite.
    NonFiniteCoefficient,
    /// All three normal components are zero.
    ZeroNormal,
    /// Normalization overflowed or rounded a nonzero coefficient to zero.
    UnrepresentablePlane,
    /// The velocity gain is nonfinite or nonpositive.
    InvalidGain,
    /// The velocity bound overflowed or rounded a nonzero value to zero.
    UnrepresentableBound,
    /// A rotation or translation component is NaN or infinite.
    NonFiniteTransform,
    /// The matrix is not orthonormal with a positive determinant.
    NotRotation,
    /// The tie tolerance is NaN, infinite or negative.
    InvalidTolerance,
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
        let mut projection = 0.0;
        for (normal, coordinate) in self.outward.into_iter().zip(position) {
            let term = normal * coordinate;
            if term == 0.0 && normal != 0.0 && coordinate != 0.0 {
                return Err(PlaneError::UnrepresentableMargin);
            }
            projection += term;
        }
        let margin = self.offset - projection;
        if !margin.is_finite() {
            return Err(PlaneError::NonFiniteMargin);
        }
        Ok(margin)
    }

    /// Returns the signed Euclidean distance from `position` to the boundary.
    ///
    /// The distance has the sign of the signed margin, whatever the scale of
    /// the coefficients passed to [`KeepInPlane::new`].
    pub fn signed_distance(&self, position: [f64; 3]) -> Result<f64, PlaneError> {
        let margin = self.signed_margin(position)?;
        // Infinity normalization keeps the squared norm in [1, 3].
        let squared = dot(self.outward, self.outward);
        let mut norm = squared;
        for _ in 0..6 {
            norm = 0.5 * (norm + squared / norm);
        }
        // The norm is below two, so a nonzero margin never rounds to zero.
        Ok(margin / norm)
    }

    /// Returns this half-space in the frame `p' = rotation * p + translation`.
    ///
    /// The rotation is row-major and must be finite, orthonormal within
    /// rounding tolerance and right-handed.
    pub fn transform(
        &self,
        rotation: [[f64; 3]; 3],
        translation: [f64; 3],
    ) -> Result<Self, PlaneError> {
        let mut values = rotation.iter().flatten().chain(&translation);
        if values.any(|value| !value.is_finite()) {
            return Err(PlaneError::NonFiniteTransform);
        }
        if !is_rotation(rotation) {
            return Err(PlaneError::NotRotation);
        }
        let mut outward = [0.0; 3];
        for (rotated, row) in outward.iter_mut().zip(rotation) {
            *rotated = checked_dot(row, self.outward)?;
        }
        let offset = self.offset + checked_dot(outward, translation)?;
        if !offset.is_finite() {
            return Err(PlaneError::UnrepresentablePlane);
        }
        Self::new(outward, offset)
    }

    /// Returns the first-order inequality `a * velocity <= b`.
    ///
    /// For `position_dot = velocity`, enforcing `h_dot + gain * h >= 0`
    /// gives the normalized outward row `a` and the bound `b = gain * h`,
    /// where `h` is the signed margin. The gain must be finite and positive.
    pub fn velocity_row(
        &self,
        position: [f64; 3],
        gain: f64,
    ) -> Result<(Mat<1, 3>, ColVec<1>), PlaneError> {
        if !gain.is_finite() || gain <= 0.0 {
            return Err(PlaneError::InvalidGain);
        }
        let margin = self.signed_margin(position)?;
        let bound = gain * margin;
        if !bound.is_finite() || (bound == 0.0 && margin != 0.0) {
            return Err(PlaneError::UnrepresentableBound);
        }
        Ok((
            Mat {
                data: [self.outward],
            },
            Mat { data: [[bound]] },
        ))
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn checked_dot(a: [f64; 3], b: [f64; 3]) -> Result<f64, PlaneError> {
    let lost = |(x, y)| x * y == 0.0 && x != 0.0 && y != 0.0;
    let sum = dot(a, b);
    if !sum.is_finite() || a.into_iter().zip(b).any(lost) {
        return Err(PlaneError::UnrepresentablePlane);
    }
    Ok(sum)
}

fn is_rotation(m: [[f64; 3]; 3]) -> bool {
    const TOLERANCE: f64 = 1e-9;
    // Bounding the entries first keeps the products below finite.
    if m.iter().flatten().any(|v| v.abs() > 1.0 + TOLERANCE) {
        return false;
    }
    let [a, b, c] = m;
    let unit = |v| (dot(v, v) - 1.0).abs() <= TOLERANCE;
    let orthogonal = |u, v| dot(u, v).abs() <= TOLERANCE;
    let cross = [
        b[1] * c[2] - b[2] * c[1],
        b[2] * c[0] - b[0] * c[2],
        b[0] * c[1] - b[1] * c[0],
    ];
    unit(a)
        && unit(b)
        && unit(c)
        && orthogonal(a, b)
        && orthogonal(a, c)
        && orthogonal(b, c)
        && dot(a, cross) > 0.0
}
