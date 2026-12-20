use crate::support::{require_direction, Hull, OrientedBox, Sphere, SupportError};
use aegis_linalg::{ColVec, Mat};

fn vertex_precedes(left: &ColVec<3>, right: &ColVec<3>) -> bool {
    for ([left_value], [right_value]) in left.data.iter().zip(right.data.iter()) {
        if left_value < right_value {
            return true;
        }
        if left_value > right_value {
            return false;
        }
    }
    false
}

fn same_vertex(left: &ColVec<3>, right: &ColVec<3>) -> bool {
    left.data
        .iter()
        .zip(right.data.iter())
        .all(|([left_value], [right_value])| left_value == right_value)
}

pub(crate) fn prefer_tied_vertex(
    candidate: &ColVec<3>,
    candidate_index: usize,
    best: &ColVec<3>,
    best_index: usize,
) -> bool {
    if vertex_precedes(candidate, best) {
        return true;
    }
    same_vertex(candidate, best) && candidate_index < best_index
}

/// Support point together with the source index that produced it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportWitness {
    /// Extreme point in the search direction.
    pub point: ColVec<3>,
    /// Source index of the selected vertex or feature.
    pub index: usize,
}

/// Minkowski support pair that retains both source witnesses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinkowskiSupport {
    /// Difference of the left and right support points.
    pub difference: ColVec<3>,
    /// Witness on the left shape.
    pub left: SupportWitness,
    /// Witness on the right shape.
    pub right: SupportWitness,
}

/// Convex body that returns a support point and its source index.
pub trait SupportWitnessMap {
    /// Returns the support witness maximizing the inner product with `direction`.
    fn support_witness(&self, direction: &ColVec<3>) -> Result<SupportWitness, SupportError>;
}

impl SupportWitnessMap for Sphere {
    fn support_witness(&self, direction: &ColVec<3>) -> Result<SupportWitness, SupportError> {
        Ok(SupportWitness {
            point: self.support_point(direction)?,
            index: 0,
        })
    }
}

impl SupportWitnessMap for OrientedBox {
    fn support_witness(&self, direction: &ColVec<3>) -> Result<SupportWitness, SupportError> {
        let (point, index) = self.support_vertex(direction)?;
        Ok(SupportWitness { point, index })
    }
}

impl<const N: usize> SupportWitnessMap for Hull<N> {
    fn support_witness(&self, direction: &ColVec<3>) -> Result<SupportWitness, SupportError> {
        let (point, index) = self.support_vertex(direction)?;
        Ok(SupportWitness { point, index })
    }
}

fn opposite(direction: &ColVec<3>) -> ColVec<3> {
    Mat {
        data: [
            [-direction.data[0][0]],
            [-direction.data[1][0]],
            [-direction.data[2][0]],
        ],
    }
}

fn subtract(left: &ColVec<3>, right: &ColVec<3>) -> Result<ColVec<3>, SupportError> {
    let mut difference = Mat {
        data: [[0.0], [0.0], [0.0]],
    };
    for (([value], [left_value]), [right_value]) in difference
        .data
        .iter_mut()
        .zip(left.data.iter())
        .zip(right.data.iter())
    {
        *value = left_value - right_value;
        if !value.is_finite() {
            return Err(SupportError::NonFiniteResult);
        }
    }
    Ok(difference)
}

/// Returns the Minkowski support pair for `left` and `right` in `direction`.
pub fn minkowski_support<L, R>(
    left: &L,
    right: &R,
    direction: &ColVec<3>,
) -> Result<MinkowskiSupport, SupportError>
where
    L: SupportWitnessMap,
    R: SupportWitnessMap,
{
    require_direction(direction)?;
    let left_witness = left.support_witness(direction)?;
    let right_witness = right.support_witness(&opposite(direction))?;
    Ok(MinkowskiSupport {
        difference: subtract(&left_witness.point, &right_witness.point)?,
        left: left_witness,
        right: right_witness,
    })
}
