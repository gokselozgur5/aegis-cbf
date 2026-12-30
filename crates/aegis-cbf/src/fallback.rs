//! Bounded control selection with a preconfigured braking action.

use aegis_linalg::ColVec;

/// Failure to configure a braking action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrakingConfigError {
    NonFinite { channel: usize },
    ReversedBounds { channel: usize },
    BrakingOutOfBounds { channel: usize },
}

/// Validated actuator bounds and a fixed braking action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrakingFilter<const N: usize> {
    lower: ColVec<N>,
    upper: ColVec<N>,
    braking: ColVec<N>,
}

impl<const N: usize> BrakingFilter<N> {
    /// Requires finite, ordered bounds and a finite braking value within each interval.
    pub fn new(
        lower: ColVec<N>,
        upper: ColVec<N>,
        braking: ColVec<N>,
    ) -> Result<Self, BrakingConfigError> {
        for channel in 0..N {
            let [min] = lower.data[channel];
            let [max] = upper.data[channel];
            let [value] = braking.data[channel];
            if !min.is_finite() || !max.is_finite() || !value.is_finite() {
                return Err(BrakingConfigError::NonFinite { channel });
            }
            if min > max {
                return Err(BrakingConfigError::ReversedBounds { channel });
            }
            if value < min || value > max {
                return Err(BrakingConfigError::BrakingOutOfBounds { channel });
            }
        }
        Ok(Self {
            lower,
            upper,
            braking,
        })
    }
}

/// Why the configured braking action was selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackReason {
    /// A state component or a stored QP coefficient was nonfinite.
    NonFiniteInput,
    /// The solver detected a contradiction among the hard constraints.
    PrimalInfeasible,
    /// The feasible-start search exhausted its projection budget.
    FeasibleStartLimit,
    /// The active-set search exhausted its iteration budget.
    IterationLimit,
    /// The QP storage has insufficient capacity for its rows and actuator bounds.
    RowCapacityExceeded,
    /// The solver failed to produce a checked solution for another reason.
    SolveFailed(aegis_qp::ActiveSetError),
    /// The returned control failed the final actuator bounds check.
    ControlOutOfBounds,
}

impl From<aegis_qp::ActiveSetError> for FallbackReason {
    fn from(error: aegis_qp::ActiveSetError) -> Self {
        use aegis_linalg::AegisError;
        use aegis_qp::ActiveSetError;

        match error {
            ActiveSetError::ConstantRowInfeasible { .. }
            | ActiveSetError::FeasibleStart(AegisError::PrimalInfeasible) => Self::PrimalInfeasible,
            ActiveSetError::FeasibleStart(AegisError::IterationLimitReached) => {
                Self::FeasibleStartLimit
            }
            ActiveSetError::IterationLimitReached => Self::IterationLimit,
            other => Self::SolveFailed(other),
        }
    }
}

/// Control selected for the current filter invocation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FilterOutcome<const N: usize> {
    /// The checked solution with actuator bounds enforced.
    Optimal(ColVec<N>),
    /// The configured braking action and the reason it was selected.
    FallbackBraking {
        control: ColVec<N>,
        reason: FallbackReason,
    },
}

impl<const N: usize> BrakingFilter<N> {
    /// Solves a control-only QP for the supplied state and appends actuator rows.
    /// The QP must have room for two more rows per channel and have a
    /// symmetric positive-definite Hessian. Assemble its coefficients from the current state.
    /// Feasible regions without a strict interior can exhaust the projection budget.
    pub fn filter<const X: usize, const M: usize>(
        &self,
        state: &ColVec<X>,
        mut problem: aegis_qp::QpProblem<N, M>,
        phase_one_budget: usize,
        max_iter: usize,
    ) -> FilterOutcome<N> {
        let mut solve = || {
            if state.data.iter().any(|[value]| !value.is_finite()) {
                return Err(FallbackReason::NonFiniteInput);
            }
            if problem.active_rows > M || (M - problem.active_rows) / 2 < N {
                return Err(FallbackReason::RowCapacityExceeded);
            }
            problem
                .validate()
                .map_err(|_| FallbackReason::NonFiniteInput)?;
            let limits = self.lower.data.iter().zip(&self.upper.data);
            for (channel, (&[lower], &[upper])) in limits.enumerate() {
                for (sign, limit) in [(1.0, upper), (-1.0, -lower)] {
                    let row = problem.active_rows;
                    let coefficients = problem.a.data.get_mut(row);
                    let bound = problem.b.data.get_mut(row);
                    let (Some(coefficients), Some(bound)) = (coefficients, bound) else {
                        return Err(FallbackReason::RowCapacityExceeded);
                    };
                    *coefficients = core::array::from_fn(|i| if i == channel { sign } else { 0.0 });
                    *bound = [limit];
                    problem.active_rows += 1;
                }
            }
            let control = problem.solve_active_set(phase_one_budget, max_iter)?.primal;
            let limits = self.lower.data.iter().zip(&self.upper.data);
            limits
                .zip(&control.data)
                .all(|(([lower], [upper]), [value])| (lower..=upper).contains(&value))
                .then_some(control)
                .ok_or(FallbackReason::ControlOutOfBounds)
        };
        match solve() {
            Ok(control) => FilterOutcome::Optimal(control),
            Err(reason) => FilterOutcome::FallbackBraking {
                control: self.braking,
                reason,
            },
        }
    }
}
