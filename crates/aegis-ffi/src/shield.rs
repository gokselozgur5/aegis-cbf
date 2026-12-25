use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_linalg::ColVec;
use aegis_qp::QpProblem;

use crate::{ShieldInput, ShieldStatus, ShieldWorkspace};

#[derive(Debug)]
pub(crate) enum InputError {
    NonFinite,
    Budget,
    Braking,
    RowCapacity,
    Coefficient,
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
    let mut problem = QpProblem::try_from(workspace).map_err(|_| InputError::Coefficient)?;
    if problem.active_rows > ShieldWorkspace::MAX_ROWS {
        return Err(InputError::RowCapacity);
    }
    // Expand the centered cost into the native objective in absolute controls.
    for (linear, row) in problem.c.data.iter_mut().zip(workspace.h) {
        for (coefficient, nominal) in row.into_iter().zip(input.nominal) {
            linear[0] -= coefficient * nominal;
        }
    }
    problem.validate().map_err(|_| InputError::Coefficient)?;
    Ok(problem)
}

pub(crate) fn step(
    workspace: &ShieldWorkspace,
    input: &ShieldInput,
) -> Result<(ShieldStatus, [f64; 4]), InputError> {
    let filter = BrakingFilter::new(
        column(input.lower),
        column(input.upper),
        column(input.braking),
    )
    .map_err(|_| InputError::Braking)?;
    let problem = prepare(workspace, input)?;
    let outcome = filter.filter(
        &column(input.state),
        problem,
        input.phase_one_budget as usize,
        input.iteration_budget as usize,
    );
    let status = ShieldStatus::from(&outcome);
    let control = match outcome {
        FilterOutcome::Optimal(control) | FilterOutcome::FallbackBraking { control, .. } => control,
    };
    Ok((status, control.data.map(|[value]| value)))
}
