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
            ActiveSetError::FeasibleStart(AegisError::PrimalInfeasible) => Self::PrimalInfeasible,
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
