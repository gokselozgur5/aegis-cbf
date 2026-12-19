use aegis_linalg::{AegisError, Mat};

/// One transition and its cost, with dynamics `x_next = A x + B u`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LqrStage<const NX: usize, const NU: usize> {
    pub a: Mat<NX, NX>,
    pub b: Mat<NX, NU>,
    pub q: Mat<NX, NX>,
    pub r: Mat<NU, NU>,
}

/// Failure to compute a finite-horizon feedback law.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LqrError {
    ZeroDimension,
    EmptyHorizon,
    CapacityExceeded,
    Numerical(AegisError),
}

/// Feedback gains and cost-to-go weights in chronological order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LqrSolution<const NX: usize, const NU: usize, const H: usize> {
    pub gains: [Mat<NU, NX>; H],
    pub values: [Mat<NX, NX>; H],
}
