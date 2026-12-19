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

impl<const D: usize> TrackingTerm<D> {
    /// Substitutes one affine prediction into this tracking penalty.
    pub fn condense<const N: usize>(
        &self,
        state: &crate::AffineState<D, N>,
    ) -> Result<CondensedCost<N>, crate::CondenseError> {
        use crate::CondenseError;

        let nonfinite = |_| CondenseError::NonFinite;
        let weight_t = self.weight.transpose().map_err(nonfinite)?;
        if self.weight != weight_t {
            return Err(CondenseError::NonSymmetricWeight);
        }
        let mut residual = state.offset;
        for ([value], [reference]) in residual.data.iter_mut().zip(self.reference.data) {
            *value -= reference;
        }
        let gain_t = state.gain.transpose().map_err(nonfinite)?;
        let weighted_gain = self.weight.matmul(&state.gain).map_err(nonfinite)?;
        let weighted_residual = self.weight.matmul(&residual).map_err(nonfinite)?;
        let mut hessian = gain_t.matmul(&weighted_gain).map_err(nonfinite)?;
        let linear = gain_t.matmul(&weighted_residual).map_err(nonfinite)?;
        let constant = residual
            .transpose()
            .and_then(|row| row.matmul(&weighted_residual))
            .map_err(nonfinite)?
            .data[0][0]
            * 0.5;
        for row in 0..N {
            for col in 0..row {
                let value = 0.5 * hessian.data[row][col] + 0.5 * hessian.data[col][row];
                hessian.data[row][col] = value;
                hessian.data[col][row] = value;
            }
        }
        Ok(CondensedCost {
            hessian,
            linear,
            constant,
        })
    }
}

impl<const N: usize> CondensedCost<N> {
    /// Sums objective coefficients, rejecting nonfinite results.
    pub fn checked_add(mut self, other: Self) -> Result<Self, crate::CondenseError> {
        let left = self
            .hessian
            .data
            .iter_mut()
            .flatten()
            .chain(self.linear.data.iter_mut().flatten())
            .chain(core::iter::once(&mut self.constant));
        let right = other
            .hessian
            .data
            .into_iter()
            .flatten()
            .chain(other.linear.data.into_iter().flatten())
            .chain(core::iter::once(other.constant));
        for (left, right) in left.zip(right) {
            *left += right;
            if !left.is_finite() {
                return Err(crate::CondenseError::NonFinite);
            }
        }
        Ok(self)
    }
}
