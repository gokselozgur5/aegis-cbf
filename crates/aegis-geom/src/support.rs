use aegis_linalg::{ColVec, Mat};

/// Failure to evaluate a bounded support mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportError {
    /// A shape field or search direction is NaN or infinite.
    NonFiniteInput,
    /// The shape has no vertices or a negative extent.
    EmptyShape,
    /// The search direction is the zero vector.
    ZeroDirection,
    /// The live vertex count exceeds the fixed hull capacity.
    CapacityExceeded,
    /// An intermediate or support coordinate left the finite range.
    NonFiniteResult,
}

/// Convex body that returns one extreme point in a search direction.
pub trait ConvexShape {
    /// Returns a support point maximizing the inner product with `direction`.
    fn support(&self, direction: &ColVec<3>) -> Result<ColVec<3>, SupportError>;

    /// Returns a world-space support point for a world-space search direction.
    ///
    /// The caller supplies a world-from-local rigid pose. The rotation must
    /// be orthonormal. Translation is applied to the selected point only.
    fn support_world(
        &self,
        direction: &ColVec<3>,
        rotation: &Mat<3, 3>,
        translation: &ColVec<3>,
    ) -> Result<ColVec<3>, SupportError> {
        require_direction(direction)?;
        if !finite_vec(translation) {
            return Err(SupportError::NonFiniteInput);
        }
        let inverse_rotation = rotation
            .transpose()
            .map_err(|_| SupportError::NonFiniteInput)?;
        let local_direction = inverse_rotation
            .matmul(direction)
            .map_err(|_| SupportError::NonFiniteResult)?;
        let local_point = self.support(&local_direction)?;
        let mut point = rotation
            .matmul(&local_point)
            .map_err(|_| SupportError::NonFiniteResult)?;
        for ([coordinate], [offset]) in point.data.iter_mut().zip(&translation.data) {
            *coordinate += offset;
        }
        if !finite_vec(&point) {
            return Err(SupportError::NonFiniteResult);
        }
        Ok(point)
    }
}

pub(crate) fn finite_vec(vector: &ColVec<3>) -> bool {
    vector.data.iter().all(|[value]| value.is_finite())
}

pub(crate) fn require_direction(direction: &ColVec<3>) -> Result<(), SupportError> {
    if !finite_vec(direction) {
        return Err(SupportError::NonFiniteInput);
    }
    if direction.data.iter().all(|[value]| *value == 0.0) {
        return Err(SupportError::ZeroDirection);
    }
    Ok(())
}

pub(crate) fn dot(left: &ColVec<3>, right: &ColVec<3>) -> Result<f64, SupportError> {
    let mut sum = 0.0;
    for ([a], [b]) in left.data.iter().zip(right.data.iter()) {
        sum += a * b;
    }
    if sum.is_finite() {
        Ok(sum)
    } else {
        Err(SupportError::NonFiniteResult)
    }
}

pub(crate) fn column(matrix: &Mat<3, 3>, index: usize) -> ColVec<3> {
    Mat {
        data: [
            [matrix.data[0][index]],
            [matrix.data[1][index]],
            [matrix.data[2][index]],
        ],
    }
}

pub(crate) fn positive_sqrt(value: f64) -> f64 {
    const SCALE: f64 = (1u64 << 54) as f64;
    let (scaled, correction) = if value < f64::MIN_POSITIVE {
        (value * SCALE, (1u64 << 27) as f64)
    } else {
        (value, 1.0)
    };
    let mut root = f64::from_bits((scaled.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..6 {
        root = 0.5 * (root + scaled / root);
    }
    root / correction
}

/// Sphere defined by a finite center and a nonnegative radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub center: ColVec<3>,
    pub radius: f64,
}

impl Sphere {
    pub(crate) fn support_point(&self, direction: &ColVec<3>) -> Result<ColVec<3>, SupportError> {
        require_direction(direction)?;
        if !finite_vec(&self.center) || !self.radius.is_finite() {
            return Err(SupportError::NonFiniteInput);
        }
        if self.radius < 0.0 {
            return Err(SupportError::EmptyShape);
        }
        let length_sq = dot(direction, direction)?;
        let length = positive_sqrt(length_sq);
        if !length.is_finite() || length == 0.0 {
            return Err(SupportError::NonFiniteResult);
        }
        let mut point = self.center;
        for ([coordinate], [axis]) in point.data.iter_mut().zip(direction.data.iter()) {
            *coordinate += self.radius * (*axis / length);
            if !coordinate.is_finite() {
                return Err(SupportError::NonFiniteResult);
            }
        }
        Ok(point)
    }
}

impl ConvexShape for Sphere {
    fn support(&self, direction: &ColVec<3>) -> Result<ColVec<3>, SupportError> {
        self.support_point(direction)
    }
}

/// Oriented box with a finite center, axis columns and nonnegative half-extents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedBox {
    pub center: ColVec<3>,
    pub axes: Mat<3, 3>,
    pub half_extents: [f64; 3],
}

impl OrientedBox {
    pub(crate) fn vertex(&self, mask: usize) -> Result<ColVec<3>, SupportError> {
        let mut point = self.center;
        for axis in 0..3 {
            let sign = if mask & (1 << axis) == 0 { -1.0 } else { 1.0 };
            let scale = sign * self.half_extents[axis];
            let column = column(&self.axes, axis);
            for ([coordinate], [component]) in point.data.iter_mut().zip(column.data.iter()) {
                *coordinate += scale * component;
                if !coordinate.is_finite() {
                    return Err(SupportError::NonFiniteResult);
                }
            }
        }
        Ok(point)
    }
}

impl OrientedBox {
    pub(crate) fn support_vertex(
        &self,
        direction: &ColVec<3>,
    ) -> Result<(ColVec<3>, usize), SupportError> {
        require_direction(direction)?;
        if !finite_vec(&self.center)
            || self
                .axes
                .data
                .iter()
                .flatten()
                .any(|value| !value.is_finite())
            || self.half_extents.iter().any(|value| !value.is_finite())
        {
            return Err(SupportError::NonFiniteInput);
        }
        if self.half_extents.iter().any(|extent| *extent < 0.0) {
            return Err(SupportError::EmptyShape);
        }
        let mut best = self.vertex(0)?;
        let mut best_dot = dot(&best, direction)?;
        let mut best_mask = 0;
        for mask in 1..8 {
            let candidate = self.vertex(mask)?;
            let candidate_dot = dot(&candidate, direction)?;
            if candidate_dot > best_dot {
                best = candidate;
                best_dot = candidate_dot;
                best_mask = mask;
            }
        }
        Ok((best, best_mask))
    }
}

impl ConvexShape for OrientedBox {
    fn support(&self, direction: &ColVec<3>) -> Result<ColVec<3>, SupportError> {
        Ok(self.support_vertex(direction)?.0)
    }
}

/// Finite vertex hull with a live count bounded by the array capacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull<const N: usize> {
    pub vertices: [ColVec<3>; N],
    pub count: usize,
}

impl<const N: usize> Hull<N> {
    pub(crate) fn support_vertex(
        &self,
        direction: &ColVec<3>,
    ) -> Result<(ColVec<3>, usize), SupportError> {
        require_direction(direction)?;
        if self.count == 0 {
            return Err(SupportError::EmptyShape);
        }
        if self.count > N {
            return Err(SupportError::CapacityExceeded);
        }
        let live = &self.vertices[..self.count];
        if live.iter().any(|vertex| !finite_vec(vertex)) {
            return Err(SupportError::NonFiniteInput);
        }
        let mut best = live[0];
        let mut best_dot = dot(&best, direction)?;
        let mut best_index = 0;
        for (index, vertex) in live.iter().enumerate().skip(1) {
            let candidate_dot = dot(vertex, direction)?;
            if candidate_dot > best_dot
                || (candidate_dot == best_dot
                    && crate::witness::prefer_tied_vertex(vertex, index, &best, best_index))
            {
                best = *vertex;
                best_dot = candidate_dot;
                best_index = index;
            }
        }
        Ok((best, best_index))
    }
}

impl<const N: usize> ConvexShape for Hull<N> {
    fn support(&self, direction: &ColVec<3>) -> Result<ColVec<3>, SupportError> {
        Ok(self.support_vertex(direction)?.0)
    }
}
