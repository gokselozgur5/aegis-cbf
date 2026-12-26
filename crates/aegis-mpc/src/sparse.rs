use aegis_linalg::{ldlt, AegisError, ColVec, Mat};

use crate::{riccati::backward_step, LinearModel, PredictionError, TrackingTerm};

/// Failure to evaluate or minimize a sparse horizon objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SparseError {
    Prediction(PredictionError),
    StageCountMismatch,
    NonSymmetricWeight,
    NonFinite,
    /// A control block is not positive definite or the recursion overflowed.
    Numerical(AegisError),
}

impl From<AegisError> for SparseError {
    fn from(error: AegisError) -> Self {
        Self::Numerical(error)
    }
}

impl From<PredictionError> for SparseError {
    fn from(error: PredictionError) -> Self {
        Self::Prediction(error)
    }
}

/// Minimizing controls and the successor states they produce.
///
/// Unused entries are zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SparseSolution<const NX: usize, const NU: usize, const H: usize> {
    pub states: [ColVec<NX>; H],
    pub controls: [ColVec<NU>; H],
}

/// Computes `weight * (value - reference)`, rejecting asymmetric weights.
fn gradient<const D: usize>(
    term: &TrackingTerm<D>,
    value: &ColVec<D>,
) -> Result<ColVec<D>, SparseError> {
    if term.weight != term.weight.transpose()? {
        return Err(SparseError::NonSymmetricWeight);
    }
    let mut delta = *value;
    for ([entry], [target]) in delta.data.iter_mut().zip(term.reference.data) {
        *entry -= target;
    }
    Ok(term.weight.matmul(&delta)?)
}

fn add<const R: usize, const C: usize>(mut left: Mat<R, C>, right: &Mat<R, C>) -> Mat<R, C> {
    for (value, delta) in left
        .data
        .iter_mut()
        .flatten()
        .zip(right.data.iter().flatten())
    {
        *value += delta;
    }
    left
}

fn penalty<const D: usize>(term: &TrackingTerm<D>, value: &ColVec<D>) -> Result<f64, SparseError> {
    let weighted = gradient(term, value).map_err(|error| match error {
        SparseError::Numerical(_) => SparseError::NonFinite,
        other => other,
    })?;
    let pairs = value
        .data
        .iter()
        .zip(term.reference.data)
        .zip(weighted.data);
    Ok(0.5 * pairs.map(|(([v], [r]), [w])| (v - r) * w).sum::<f64>())
}

/// Stage equalities `x[k+1] - A[k] x[k] - B[k] u[k] = c[k]`, one block per step.
///
/// The fixed initial state is folded into the first right-hand side, so the
/// first stage has a zero `a` block and `offset = A[0] x0 + c[0]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SparseHorizon<const NX: usize, const NU: usize, const H: usize> {
    stages: [LinearModel<NX, NU>; H],
    horizon: usize,
}

impl<const NX: usize, const NU: usize, const H: usize> SparseHorizon<NX, NU, H> {
    /// Retains one block per transition. The horizon must be in `1..=H`.
    pub fn new(
        initial: &ColVec<NX>,
        models: &[LinearModel<NX, NU>],
    ) -> Result<Self, PredictionError> {
        let first = models.first().ok_or(PredictionError::EmptyHorizon)?;
        if models.len() > H {
            return Err(PredictionError::CapacityExceeded);
        }
        let mut stages = [*first; H];
        stages[..models.len()].copy_from_slice(models);
        stages[0].offset = first.step(initial, &ColVec { data: [[0.0]; NU] })?;
        stages[0].a = Mat {
            data: [[0.0; NX]; NX],
        };
        Ok(Self {
            stages,
            horizon: models.len(),
        })
    }

    /// Stage blocks in time order. Each `offset` is that stage's right-hand side.
    pub fn stages(&self) -> &[LinearModel<NX, NU>] {
        &self.stages[..self.horizon]
    }

    /// Equality residuals for successor states `x[1..]` and controls `u[0..]`.
    ///
    /// Unused output entries are zero.
    pub fn residuals(
        &self,
        states: &[ColVec<NX>],
        controls: &[ColVec<NU>],
    ) -> Result<[ColVec<NX>; H], PredictionError> {
        if states.len() != self.horizon || controls.len() != self.horizon {
            return Err(PredictionError::ControlCountMismatch);
        }
        let mut residuals = [ColVec { data: [[0.0]; NX] }; H];
        let mut previous = ColVec { data: [[0.0]; NX] };
        let pairs = states.iter().zip(controls);
        for ((stage, (state, control)), output) in
            self.stages().iter().zip(pairs).zip(&mut residuals)
        {
            let predicted = stage.step(&previous, control)?;
            for ((out, [x]), [p]) in output.data.iter_mut().zip(state.data).zip(predicted.data) {
                out[0] = x - p;
                if !out[0].is_finite() {
                    return Err(PredictionError::NonFinite);
                }
            }
            previous = *state;
        }
        Ok(residuals)
    }

    /// Tracking objective with the same terms as `PredictionMap::condense_cost`.
    ///
    /// Does not check that the states satisfy the stage equalities.
    pub fn objective(
        &self,
        states: &[ColVec<NX>],
        controls: &[ColVec<NU>],
        state_terms: &[TrackingTerm<NX>],
        input_terms: &[TrackingTerm<NU>],
        terminal: &TrackingTerm<NX>,
    ) -> Result<f64, SparseError> {
        let h = self.horizon;
        if [
            states.len(),
            controls.len(),
            state_terms.len(),
            input_terms.len(),
        ] != [h; 4]
        {
            return Err(SparseError::StageCountMismatch);
        }
        let mut total = penalty(terminal, &states[h - 1])?;
        for (term, state) in state_terms.iter().zip(states) {
            total += penalty(term, state)?;
        }
        for (term, control) in input_terms.iter().zip(controls) {
            total += penalty(term, control)?;
        }
        Some(total)
            .filter(|value| value.is_finite())
            .ok_or(SparseError::NonFinite)
    }

    /// Minimizes `objective` subject to the stage equalities.
    ///
    /// A backward Riccati pass and a forward rollout use one block per stage.
    /// State weights must be positive semidefinite and each effective control
    /// block positive definite.
    pub fn minimize(
        &self,
        state_terms: &[TrackingTerm<NX>],
        input_terms: &[TrackingTerm<NU>],
        terminal: &TrackingTerm<NX>,
    ) -> Result<SparseSolution<NX, NU, H>, SparseError> {
        let h = self.horizon;
        if [state_terms.len(), input_terms.len()] != [h; 2] {
            return Err(SparseError::StageCountMismatch);
        }
        let mut gains = [Mat {
            data: [[0.0; NX]; NU],
        }; H];
        let mut shifts = [ColVec { data: [[0.0]; NU] }; H];
        let zero_x = ColVec { data: [[0.0]; NX] };
        let zero_u = ColVec { data: [[0.0]; NU] };
        // Cost-to-go of the successor state: `0.5 x' value x + slope' x`.
        let mut value = add(terminal.weight, &state_terms[h - 1].weight);
        let mut slope = add(
            gradient(terminal, &zero_x)?,
            &gradient(&state_terms[h - 1], &zero_x)?,
        );
        for (k, stage) in self.stages().iter().enumerate().rev() {
            let (a, b) = (&stage.a, &stage.b);
            let bt = b.transpose()?;
            let shifted = add(value.matmul(&stage.offset)?, &slope);
            let linear = add(bt.matmul(&shifted)?, &gradient(&input_terms[k], &zero_u)?);
            let block = add(input_terms[k].weight, &bt.matmul(&value.matmul(b)?)?);
            // Mirror one triangle so roundoff cannot break symmetry.
            let block = Mat {
                data: core::array::from_fn(|i| {
                    core::array::from_fn(|j| block.data[i.max(j)][i.min(j)])
                }),
            };
            shifts[k] = ldlt(&block)?.solve(&linear)?;
            shifts[k]
                .data
                .iter_mut()
                .for_each(|[entry]| *entry = -*entry);
            // The first stage has no free state, so only its shift is needed.
            if k > 0 {
                let mut next = state_terms[k - 1].weight;
                backward_step(
                    a,
                    b,
                    &mut next,
                    input_terms[k].weight,
                    &value,
                    &mut gains[k],
                )?;
                slope = add(
                    a.transpose()?.matmul(&shifted)?,
                    &gains[k].transpose()?.matmul(&linear)?,
                );
                slope = add(slope, &gradient(&state_terms[k - 1], &zero_x)?);
                value = next;
            }
        }
        self.rollout(&gains, &shifts)
    }

    fn rollout(
        &self,
        gains: &[Mat<NU, NX>; H],
        shifts: &[ColVec<NU>; H],
    ) -> Result<SparseSolution<NX, NU, H>, SparseError> {
        let mut solution = SparseSolution {
            states: [ColVec { data: [[0.0]; NX] }; H],
            controls: [ColVec { data: [[0.0]; NU] }; H],
        };
        let mut state = ColVec { data: [[0.0]; NX] };
        for (k, stage) in self.stages().iter().enumerate() {
            solution.controls[k] = add(gains[k].matmul(&state)?, &shifts[k]);
            state = stage.step(&state, &solution.controls[k])?;
            solution.states[k] = state;
        }
        Ok(solution)
    }
}
