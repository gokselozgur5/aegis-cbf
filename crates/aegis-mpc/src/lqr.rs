use aegis_linalg::{AegisError, Mat};

use crate::riccati::backward_step;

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
    NonFiniteWeight,
    AsymmetricWeight,
    Numerical(AegisError),
}

/// Feedback gains and cost-to-go weights in chronological order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LqrSolution<const NX: usize, const NU: usize, const H: usize> {
    pub gains: [Mat<NU, NX>; H],
    pub values: [Mat<NX, NX>; H],
}

fn empty_solution<const NX: usize, const NU: usize, const H: usize>() -> LqrSolution<NX, NU, H> {
    LqrSolution {
        gains: [Mat {
            data: [[0.0; NX]; NU],
        }; H],
        values: [Mat {
            data: [[0.0; NX]; NX],
        }; H],
    }
}

fn validate_problem<const NX: usize, const NU: usize, const H: usize>(
    stages: &[LqrStage<NX, NU>],
    terminal: &Mat<NX, NX>,
) -> Result<(), LqrError> {
    match stages.len() {
        _ if NX == 0 || NU == 0 => return Err(LqrError::ZeroDimension),
        0 => return Err(LqrError::EmptyHorizon),
        len if len > H => return Err(LqrError::CapacityExceeded),
        _ => {}
    }
    validate_weight(terminal)?;
    for stage in stages {
        validate_weight(&stage.q)?;
        validate_weight(&stage.r)?;
    }
    Ok(())
}

/// Computes signed gains for `u = K x`. Unused output entries are zero.
///
/// The cost is `x^T Q x + u^T R u` per stage, plus the terminal quadratic.
/// All weights must be finite and symmetric. The caller supplies positive
/// semidefinite state weights and positive semidefinite control weights.
/// Each effective control block must be positive definite.
pub fn finite_horizon_lqr<const NX: usize, const NU: usize, const H: usize>(
    stages: &[LqrStage<NX, NU>],
    terminal: &Mat<NX, NX>,
) -> Result<LqrSolution<NX, NU, H>, LqrError> {
    let mut solution = empty_solution();
    finite_horizon_lqr_into(stages, terminal, &mut solution)?;
    Ok(solution)
}

/// Writes gains and cost-to-go into `solution` only after a successful solve.
///
/// A nonsymmetric or otherwise invalid terminal cost leaves `solution` unchanged.
pub fn finite_horizon_lqr_into<const NX: usize, const NU: usize, const H: usize>(
    stages: &[LqrStage<NX, NU>],
    terminal: &Mat<NX, NX>,
    solution: &mut LqrSolution<NX, NU, H>,
) -> Result<(), LqrError> {
    validate_problem::<NX, NU, H>(stages, terminal)?;
    *solution = fill_solution(stages, terminal)?;
    Ok(())
}

fn fill_solution<const NX: usize, const NU: usize, const H: usize>(
    stages: &[LqrStage<NX, NU>],
    terminal: &Mat<NX, NX>,
) -> Result<LqrSolution<NX, NU, H>, LqrError> {
    let mut result = empty_solution();
    let mut next = *terminal;
    for (index, stage) in stages.iter().enumerate().rev() {
        let mut value = stage.q;
        backward_step(
            &stage.a,
            &stage.b,
            &mut value,
            stage.r,
            &next,
            &mut result.gains[index],
        )
        .map_err(LqrError::Numerical)?;
        result.values[index] = value;
        next = value;
    }
    Ok(result)
}

fn validate_weight<const N: usize>(weight: &Mat<N, N>) -> Result<(), LqrError> {
    let transpose = weight.transpose().map_err(|_| LqrError::NonFiniteWeight)?;
    if *weight != transpose {
        return Err(LqrError::AsymmetricWeight);
    }
    Ok(())
}
