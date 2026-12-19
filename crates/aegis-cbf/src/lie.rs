//! Checked first-order Lie derivatives and control inequalities.

use aegis_linalg::{ColVec, Mat};

use crate::affine::{
    evaluate_barrier, evaluate_dynamics, BarrierConstraint, ControlAffineSystem, EvaluationError,
};

/// Failure to evaluate a first-order barrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LieError {
    /// The state or a model output failed validation.
    Evaluation(EvaluationError),
    /// A Lie derivative is nonfinite.
    NonFiniteDerivative,
}

/// Barrier value and its derivatives along the drift and input directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LieDerivatives<const M: usize> {
    /// Barrier value at the supplied state.
    pub value: f64,
    /// Derivative along the drift.
    pub drift: f64,
    /// Derivative along each input direction.
    pub control: Mat<1, M>,
}

/// Evaluates the barrier and dynamics, then computes their Lie derivatives.
pub fn evaluate_lie<const N: usize, const M: usize>(
    system: &(impl ControlAffineSystem<N, M> + ?Sized),
    barrier: &(impl BarrierConstraint<N> + ?Sized),
    state: &ColVec<N>,
) -> Result<LieDerivatives<M>, LieError> {
    let (value, gradient) = evaluate_barrier(barrier, state).map_err(LieError::Evaluation)?;
    let (drift, input) = evaluate_dynamics(system, state).map_err(LieError::Evaluation)?;
    let derivative_error = |_| LieError::NonFiniteDerivative;
    let gradient = gradient.transpose().map_err(derivative_error)?;
    let drift = gradient.matmul(&drift).map_err(derivative_error)?.data[0][0];
    let control = gradient.matmul(&input).map_err(derivative_error)?;
    Ok(LieDerivatives {
        value,
        drift,
        control,
    })
}
