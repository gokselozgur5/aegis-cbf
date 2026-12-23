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
