use aegis_cbf::fallback::{FallbackReason, FilterOutcome};

/// Stable signed 32-bit status codes for the C interface.
///
/// The C entry point leaves output untouched for `InvalidInput`. Other
/// non-optimal statuses write the configured braking control.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum ShieldStatus {
    /// The shield selected a checked optimal control.
    Optimal = 0,
    /// The shield selected braking after another solve or control check failure.
    Fallback = 1,
    /// The C boundary rejected a buffer or an input value.
    InvalidInput = 2,
    /// The hard constraints were infeasible.
    Infeasible = 3,
    /// The feasible-start or active-set budget was exhausted.
    Exhausted = 4,
}

/// An unrecognized C status code, preserved verbatim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnknownStatusCode(pub i32);

impl TryFrom<i32> for ShieldStatus {
    type Error = UnknownStatusCode;

    fn try_from(code: i32) -> Result<Self, Self::Error> {
        match code {
            value if value == Self::Optimal as i32 => Ok(Self::Optimal),
            value if value == Self::Fallback as i32 => Ok(Self::Fallback),
            value if value == Self::InvalidInput as i32 => Ok(Self::InvalidInput),
            value if value == Self::Infeasible as i32 => Ok(Self::Infeasible),
            value if value == Self::Exhausted as i32 => Ok(Self::Exhausted),
            _ => Err(UnknownStatusCode(code)),
        }
    }
}

impl<const N: usize> From<&FilterOutcome<N>> for ShieldStatus {
    /// Classifies the selected outcome without copying its control vector.
    fn from(outcome: &FilterOutcome<N>) -> Self {
        match outcome {
            FilterOutcome::Optimal(_) => Self::Optimal,
            FilterOutcome::FallbackBraking { reason, .. } => match reason {
                FallbackReason::NonFiniteInput | FallbackReason::RowCapacityExceeded => {
                    Self::InvalidInput
                }
                FallbackReason::PrimalInfeasible => Self::Infeasible,
                FallbackReason::FeasibleStartLimit | FallbackReason::IterationLimit => {
                    Self::Exhausted
                }
                FallbackReason::SolveFailed(_) | FallbackReason::ControlOutOfBounds => {
                    Self::Fallback
                }
            },
        }
    }
}
