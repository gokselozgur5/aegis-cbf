use aegis_linalg::{ColVec, Mat};

/// A penalty of `0.5 * (value - reference)^T * weight * (value - reference)`.
///
/// The weight must be finite and symmetric. For a convex objective, the
/// caller must supply positive semidefinite weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackingTerm<const D: usize> {
    pub weight: Mat<D, D>,
    pub reference: ColVec<D>,
}

/// Reduced objective `0.5 * u^T * hessian * u + linear^T * u + constant`.
#[derive(Clone, Debug, PartialEq)]
pub struct CondensedCost<const N: usize> {
    pub hessian: Mat<N, N>,
    pub linear: ColVec<N>,
    pub constant: f64,
}

impl<const N: usize> Default for CondensedCost<N> {
    fn default() -> Self {
        Self {
            hessian: Mat {
                data: [[0.0; N]; N],
            },
            linear: ColVec { data: [[0.0]; N] },
            constant: 0.0,
        }
    }
}
