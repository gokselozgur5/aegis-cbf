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
    ///
    /// A zero input dimension is rejected before the weight is examined.
    pub fn condense<const N: usize>(
        &self,
        state: &crate::AffineState<D, N>,
    ) -> Result<CondensedCost<N>, crate::CondenseError> {
        use crate::CondenseError;

        if D == 0 {
            return Err(crate::PredictionError::ZeroDimension.into());
        }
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
                let value = hessian.data[row][col].midpoint(hessian.data[col][row]);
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

    /// Penalizes each input change over `horizon`, starting from `previous`.
    ///
    /// The reference is the desired change between consecutive inputs.
    /// A zero input dimension is rejected before the horizon is examined.
    pub fn condense_rates<const N: usize>(
        &self,
        previous: &ColVec<D>,
        horizon: usize,
    ) -> Result<CondensedCost<N>, crate::CondenseError> {
        use crate::CondenseError;

        if D == 0 {
            return Err(crate::PredictionError::ZeroDimension.into());
        }
        if horizon == 0 {
            return Err(crate::PredictionError::EmptyHorizon.into());
        }
        if horizon.checked_mul(D).is_none_or(|count| count > N) {
            return Err(CondenseError::CapacityExceeded);
        }
        let mut cost = CondensedCost::default();
        for step in 0..horizon {
            let mut change = crate::AffineState {
                gain: Mat {
                    data: [[0.0; N]; D],
                },
                offset: ColVec { data: [[0.0]; D] },
            };
            for (axis, row) in change.gain.data.iter_mut().enumerate() {
                row[step * D + axis] = 1.0;
                if step > 0 {
                    row[(step - 1) * D + axis] = -1.0;
                }
            }
            if step == 0 {
                for ([offset], [value]) in change.offset.data.iter_mut().zip(previous.data) {
                    *offset = -value;
                }
            }
            cost = cost.checked_add(self.condense(&change)?)?;
        }
        Ok(cost)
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

impl<const NX: usize, const NU: usize, const H: usize, const N: usize>
    crate::PredictionMap<NX, NU, H, N>
{
    /// Sums penalties on each successor state and corresponding input.
    ///
    /// The terminal term is added to the final successor's stage penalty.
    pub fn condense_cost(
        &self,
        states: &[TrackingTerm<NX>],
        inputs: &[TrackingTerm<NU>],
        terminal: &TrackingTerm<NX>,
    ) -> Result<CondensedCost<N>, crate::CondenseError> {
        use crate::CondenseError;

        if states.len() != self.horizon || inputs.len() != self.horizon {
            return Err(CondenseError::StageCountMismatch);
        }
        let mut cost = CondensedCost::default();
        for (step, ((state, state_term), input_term)) in
            self.states().iter().zip(states).zip(inputs).enumerate()
        {
            cost = cost.checked_add(state_term.condense(state)?)?;
            cost = cost.checked_add(input_term.condense(&self.input_map(step))?)?;
        }
        cost.checked_add(terminal.condense(&self.states[self.horizon - 1])?)
    }

    pub(crate) fn input_map(&self, step: usize) -> crate::AffineState<NU, N> {
        let mut gain = Mat {
            data: [[0.0; N]; NU],
        };
        for (axis, row) in gain.data.iter_mut().enumerate() {
            row[step * NU + axis] = 1.0;
        }
        crate::AffineState {
            gain,
            offset: ColVec { data: [[0.0]; NU] },
        }
    }
}
