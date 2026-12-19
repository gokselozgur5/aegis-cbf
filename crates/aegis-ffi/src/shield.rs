use aegis_cbf::fallback::BrakingConfigError;
use aegis_linalg::{AegisError, ColVec};
use aegis_qp::QpProblem;

use crate::{ShieldInput, ShieldWorkspace};

#[derive(Debug)]
pub(crate) enum InputError {
    NonFinite,
    Budget,
    Braking(BrakingConfigError),
    Problem(AegisError),
}

fn column(values: [f64; 4]) -> ColVec<4> {
    ColVec {
        data: values.map(|value| [value]),
    }
}

fn prepare(
    workspace: &ShieldWorkspace,
    input: &ShieldInput,
) -> Result<QpProblem<4, 16>, InputError> {
    if input
        .state
        .iter()
        .chain(&input.nominal)
        .any(|x| !x.is_finite())
    {
        return Err(InputError::NonFinite);
    }
    if input.phase_one_budget.max(input.iteration_budget) > ShieldInput::MAX_BUDGET {
        return Err(InputError::Budget);
    }
    if workspace.active_rows > 8 {
        return Err(InputError::Problem(AegisError::ActiveRowCapacityExceeded));
    }
    let mut problem = QpProblem::try_from(workspace).map_err(InputError::Problem)?;
    // Expand the centered cost into the native objective in absolute controls.
    for (linear, row) in problem.c.data.iter_mut().zip(workspace.h) {
        for (coefficient, nominal) in row.into_iter().zip(input.nominal) {
            linear[0] -= coefficient * nominal;
        }
    }
    problem.validate().map_err(InputError::Problem)?;
    Ok(problem)
}
