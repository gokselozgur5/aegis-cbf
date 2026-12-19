#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AegisError {
    NonFiniteInput,
    NotPositiveDefinite,
    ActiveRowCapacityExceeded,
    IterationLimitReached,
    PrimalInfeasible,
    KktResidualViolation,
}
