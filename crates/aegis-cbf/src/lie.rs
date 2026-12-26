//! Checked first-order Lie derivatives and control inequalities.

use aegis_linalg::{ColVec, Mat};

use crate::affine::{
    evaluate_barrier, evaluate_dynamics, BarrierConstraint, ControlAffineSystem, EvaluationError,
};
use crate::alpha::{BarrierGain, GainError};

/// Failure to evaluate a first-order barrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LieError {
    /// The state or a model output failed validation.
    Evaluation(EvaluationError),
    /// A Lie derivative is nonfinite.
    NonFiniteDerivative,
    /// The barrier schedule or its sum with the drift derivative is nonfinite.
    NonFiniteBound,
    /// The drift violates the inequality and control has no effect on it.
    NoControlAuthority,
    /// Scaling produced a nonfinite value or rounded a nonzero entry to zero.
    UnrepresentableRow,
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

/// The inequality `a * u <= b`, scaled so that `a` has unit infinity norm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarrierRow<const M: usize> {
    pub a: Mat<1, M>,
    pub b: f64,
}

/// Converts `L_f h + L_g h * u + alpha(h) >= 0` to `a * u <= b`.
///
/// Supply a bounded extended class-`K_inf` function `alpha`. The row is divided
/// by the largest absolute control coefficient. Zero authority with a
/// satisfied inequality returns `Ok(None)`.
pub fn first_order_row<const N: usize, const M: usize>(
    system: &(impl ControlAffineSystem<N, M> + ?Sized),
    barrier: &(impl BarrierConstraint<N> + ?Sized),
    state: &ColVec<N>,
    alpha: impl FnOnce(f64) -> f64,
) -> Result<Option<BarrierRow<M>>, LieError> {
    let row = first_order_row_scaled(system, barrier, state, alpha)?;
    Ok(row.map(|(row, _)| row))
}

/// Like [first_order_row], also returning the positive divisor of the row.
///
/// The divisor times a residual `b - a * u` of the row is that residual in the
/// units of the unscaled inequality.
pub fn first_order_row_scaled<const N: usize, const M: usize>(
    system: &(impl ControlAffineSystem<N, M> + ?Sized),
    barrier: &(impl BarrierConstraint<N> + ?Sized),
    state: &ColVec<N>,
    alpha: impl FnOnce(f64) -> f64,
) -> Result<Option<(BarrierRow<M>, f64)>, LieError> {
    let lie = evaluate_lie(system, barrier, state)?;
    let schedule = alpha(lie.value);
    normalize_row(lie, schedule)
}

/// Failure to build a first-order row with a checked gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainRowError {
    /// The gain could not be evaluated.
    Gain(GainError),
    /// Model evaluation or row construction failed.
    Lie(LieError),
}

/// Builds the normalized first-order row using a checked extended class-`K_inf` gain.
///
/// Zero authority with a satisfied inequality returns `Ok(None)`.
pub fn first_order_row_with_gain<const N: usize, const M: usize>(
    system: &(impl ControlAffineSystem<N, M> + ?Sized),
    barrier: &(impl BarrierConstraint<N> + ?Sized),
    state: &ColVec<N>,
    gain: BarrierGain,
) -> Result<Option<BarrierRow<M>>, GainRowError> {
    let row = first_order_row_with_gain_scaled(system, barrier, state, gain)?;
    Ok(row.map(|(row, _)| row))
}

/// Like [first_order_row_with_gain], also returning the positive row divisor.
pub fn first_order_row_with_gain_scaled<const N: usize, const M: usize>(
    system: &(impl ControlAffineSystem<N, M> + ?Sized),
    barrier: &(impl BarrierConstraint<N> + ?Sized),
    state: &ColVec<N>,
    gain: BarrierGain,
) -> Result<Option<(BarrierRow<M>, f64)>, GainRowError> {
    let lie = evaluate_lie(system, barrier, state).map_err(GainRowError::Lie)?;
    let schedule = gain.evaluate(lie.value).map_err(GainRowError::Gain)?;
    normalize_row(lie, schedule).map_err(GainRowError::Lie)
}

fn normalize_row<const M: usize>(
    lie: LieDerivatives<M>,
    schedule: f64,
) -> Result<Option<(BarrierRow<M>, f64)>, LieError> {
    let bound = lie.drift + schedule;
    if !bound.is_finite() {
        return Err(LieError::NonFiniteBound);
    }
    let [control] = lie.control.data;
    let scale = control.iter().map(|v| v.abs()).fold(0.0, f64::max);
    if scale == 0.0 && bound < 0.0 {
        return Err(LieError::NoControlAuthority);
    }
    if scale == 0.0 {
        return Ok(None);
    }
    let b = bound / scale;
    let a = control.map(|v| -v / scale);
    let lost_coefficient = |(scaled, original)| scaled == 0.0 && original != 0.0;
    if !b.is_finite()
        || lost_coefficient((b, bound))
        || a.into_iter().zip(control).any(lost_coefficient)
    {
        return Err(LieError::UnrepresentableRow);
    }
    let a = Mat { data: [a] };
    Ok(Some((BarrierRow { a, b }, scale)))
}
