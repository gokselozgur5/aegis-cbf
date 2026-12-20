use crate::support::{OrientedBox, Sphere, SupportError};
use aegis_linalg::ColVec;

/// Support point together with the source index that produced it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportWitness {
    /// Extreme point in the search direction.
    pub point: ColVec<3>,
    /// Stable source index of the selected vertex or feature.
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
