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
    Numerical(AegisError),
}

/// Feedback gains and cost-to-go weights in chronological order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LqrSolution<const NX: usize, const NU: usize, const H: usize> {
    pub gains: [Mat<NU, NX>; H],
    pub values: [Mat<NX, NX>; H],
}

/// Computes signed gains for `u = K x`. Unused output entries are zero.
/// The terminal cost-to-go weight is supplied separately.
pub fn finite_horizon_lqr<const NX: usize, const NU: usize, const H: usize>(
    stages: &[LqrStage<NX, NU>],
    terminal: &Mat<NX, NX>,
) -> Result<LqrSolution<NX, NU, H>, LqrError> {
    match stages.len() {
        _ if NX == 0 || NU == 0 => return Err(LqrError::ZeroDimension),
        0 => return Err(LqrError::EmptyHorizon),
        len if len > H => return Err(LqrError::CapacityExceeded),
        _ => {}
    }
    let gains = [Mat {
        data: [[0.0; NX]; NU],
    }; H];
    let values = [Mat {
        data: [[0.0; NX]; NX],
    }; H];
    let mut result = LqrSolution { gains, values };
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
