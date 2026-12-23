use aegis_linalg::{AegisError, Mat};
use aegis_qp::{ActiveSetError, ActiveSetStep, DirectionError, QpProblem};

fn bounded_scalar(curvature: f64) -> QpProblem<1, 1> {
    QpProblem {
        h: Mat {
            data: [[curvature]],
        },
        c: Mat { data: [[-2.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    }
}

#[test]
fn singular_hessian_stops_the_solve_before_any_transition() {
    let problem = bounded_scalar(0.0);
    assert_eq!(problem.feasible_start(0).unwrap().data, [[0.0]]);

    let result = problem.solve_active_set_with_trace(0, 4, |step| {
        panic!("singular Hessian unexpectedly accepted {step:?}");
    });
    assert_eq!(
        result,
        Err(ActiveSetError::Direction(DirectionError::Hessian(
            AegisError::NotPositiveDefinite
        )))
    );
}

#[test]
fn blocking_transition_precedes_budget_exhaustion() {
    let problem = bounded_scalar(1.0);
    let mut trace = Vec::new();
    let result = problem.solve_active_set_with_trace(0, 1, |step| trace.push(step));
    assert_eq!(result, Err(ActiveSetError::IterationLimitReached));
    assert_eq!(
        trace,
        [ActiveSetStep::Advance {
            fraction: 0.5,
            blocker: Some(0),
        }]
    );

    let solution = problem.solve_active_set(0, 2).unwrap();
    assert_eq!(solution.primal.data, [[1.0]]);
    assert_eq!(solution.multipliers.data, [[1.0]]);
    assert!(solution.residuals.passes());
}
