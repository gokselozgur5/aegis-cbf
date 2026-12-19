//! Checked evaluation of control-affine dynamics.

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
