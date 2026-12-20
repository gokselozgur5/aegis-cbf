use aegis_linalg::{AegisError, ColVec, Mat};

/// Discrete nonlinear dynamics with analytic Jacobians.
pub trait DiscreteDynamics<const NX: usize, const NU: usize> {
    /// Evaluates `x_next = f(x, u)`.
    fn step(&self, state: &ColVec<NX>, control: &ColVec<NU>) -> Result<ColVec<NX>, IlqrError>;

    /// Returns `(df/dx, df/du)` at the given state and control.
    fn jacobian(
        &self,
        state: &ColVec<NX>,
        control: &ColVec<NU>,
    ) -> Result<(Mat<NX, NX>, Mat<NX, NU>), IlqrError>;
}

/// Quadratic tracking weights for iterative LQR.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadraticCost<const NX: usize, const NU: usize> {
    pub q: Mat<NX, NX>,
    pub r: Mat<NU, NU>,
    pub terminal: Mat<NX, NX>,
    pub state_ref: ColVec<NX>,
    pub control_ref: ColVec<NU>,
}

/// Caps on backward passes and line-search trials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IlqrLimits {
    pub max_backward: usize,
    pub max_line_search: usize,
}

/// Why a bounded iterative solve stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IlqrStatus {
    BackwardLimit,
    LineSearchLimit,
}

/// Failure before a valid trajectory can be retained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IlqrError {
    ZeroDimension,
    EmptyHorizon,
    CapacityExceeded,
    InvalidLimit,
    NonFinite,
    AsymmetricWeight,
    Numerical(AegisError),
}
