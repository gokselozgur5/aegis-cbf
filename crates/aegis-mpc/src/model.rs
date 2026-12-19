use aegis_linalg::{ColVec, Mat};

/// Failure to evaluate a state prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredictionError {
    ZeroDimension,
    NonFinite,
}

/// One discrete-time transition, defined by `x_next = A x + B u + offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearModel<const NX: usize, const NU: usize> {
    pub a: Mat<NX, NX>,
    pub b: Mat<NX, NU>,
    pub offset: ColVec<NX>,
}
