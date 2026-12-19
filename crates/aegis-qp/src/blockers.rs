use aegis_linalg::AegisError;

/// Failure to select a feasible step fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockingStepError {
    InvalidProblem(AegisError),
    NonFinitePrimal,
    NonFiniteDirection,
    Infeasible { row: usize },
    NonFiniteArithmetic { row: usize },
}

/// Fraction of the proposed direction and the first constraint it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockingStep {
    /// Step length relative to the proposed direction, in `[0, 1]`.
    pub fraction: f64,
    /// Original constraint row index, if the step reaches an approaching face.
    pub row: Option<usize>,
}
