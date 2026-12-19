//! Checked evaluation of control-affine dynamics and barriers.

use aegis_linalg::{ColVec, Mat};

/// A nonfinite input or model output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvaluationError {
    /// At least one state component is nonfinite.
    NonFiniteState,
    /// At least one drift component is nonfinite.
    NonFiniteDrift,
    /// At least one input matrix entry is nonfinite.
    NonFiniteInputMatrix,
    /// The barrier value is nonfinite.
    NonFiniteBarrierValue,
    /// At least one barrier gradient component is nonfinite.
    NonFiniteBarrierGradient,
}

/// Dynamics of the form `dx/dt = f(x) + G(x) u`.
pub trait ControlAffineSystem<const N: usize, const M: usize> {
    /// Returns the drift and input matrix at the finite `state`.
    ///
    /// Column `j` of the matrix multiplies input `u[j]`. Implementations
    /// should use bounded computation and return finite entries.
    fn dynamics(&self, state: &ColVec<N>) -> (ColVec<N>, Mat<N, M>);
}

/// Evaluates `system` at `state`, rejecting nonfinite state before invoking
/// the callback and rejecting nonfinite drift or input matrix afterward.
pub fn evaluate_dynamics<const N: usize, const M: usize>(
    system: &(impl ControlAffineSystem<N, M> + ?Sized),
    state: &ColVec<N>,
) -> Result<(ColVec<N>, Mat<N, M>), EvaluationError> {
    if !is_finite(state) {
        return Err(EvaluationError::NonFiniteState);
    }
    let (drift, input) = system.dynamics(state);
    if !is_finite(&drift) {
        return Err(EvaluationError::NonFiniteDrift);
    }
    if !is_finite(&input) {
        return Err(EvaluationError::NonFiniteInputMatrix);
    }
    Ok((drift, input))
}

fn is_finite<const R: usize, const C: usize>(matrix: &Mat<R, C>) -> bool {
    matrix.data.iter().flatten().all(|entry| entry.is_finite())
}

/// A differentiable scalar barrier whose safe set is defined by `h(x) >= 0`.
pub trait BarrierConstraint<const N: usize> {
    /// Returns `h(state)` and its gradient as a column vector at the finite
    /// `state`. Implementations should use bounded computation and return
    /// finite values, including when the state is outside the safe set.
    fn value_and_gradient(&self, state: &ColVec<N>) -> (f64, ColVec<N>);
}

/// Evaluates `barrier` at `state`, rejecting nonfinite state before invoking
/// the callback and rejecting nonfinite value or gradient afterward.
pub fn evaluate_barrier<const N: usize>(
    barrier: &(impl BarrierConstraint<N> + ?Sized),
    state: &ColVec<N>,
) -> Result<(f64, ColVec<N>), EvaluationError> {
    if !is_finite(state) {
        return Err(EvaluationError::NonFiniteState);
    }
    let (value, gradient) = barrier.value_and_gradient(state);
    if !value.is_finite() {
        return Err(EvaluationError::NonFiniteBarrierValue);
    }
    if !is_finite(&gradient) {
        return Err(EvaluationError::NonFiniteBarrierGradient);
    }
    Ok((value, gradient))
}
