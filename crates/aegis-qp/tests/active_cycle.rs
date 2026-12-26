use aegis_linalg::{AegisError, Mat};
use aegis_qp::{ActiveSetError, ActiveSetWorkspace, CycleReport, QpProblem};

type Outcome = (Option<ActiveSetError>, Option<CycleReport>);

fn solve<const N: usize, const M: usize>(problem: &QpProblem<N, M>, max_iter: usize) -> Outcome {
    let mut cycle = Some(CycleReport {
        step: 9,
        first_visit: 9,
    });
    let mut workspace = ActiveSetWorkspace::new();
    let result = problem.solve_active_set_with_trace_and_cycle_in(
        4,
        max_iter,
        &mut workspace,
        &mut cycle,
        |_| {},
    );
    (result.err(), cycle)
}

#[test]
fn stalled_working_set_is_named_at_exhaustion() {
    // Two copies of one face; rounding keeps the optimum on it uncertified.
    let problem = QpProblem {
        h: Mat {
            data: [[7.0, 0.0], [0.0, 7.0]],
        },
        c: Mat { data: [[-2e9]; 2] },
        a: Mat {
            data: [[1.0, 1.0]; 2],
        },
        b: Mat {
            data: [[2e9 / 7.0]; 2],
        },
        active_rows: 2,
    };
    let report = CycleReport {
        step: 1,
        first_visit: 0,
    };
    let limit = Some(ActiveSetError::IterationLimitReached);
    assert_eq!(solve(&problem, 8), (limit, Some(report)));
}

fn line(target: f64, bound: f64) -> QpProblem<1, 1> {
    QpProblem {
        h: Mat { data: [[1.0]] },
        c: Mat { data: [[-target]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[bound]] },
        active_rows: 1,
    }
}

#[test]
fn exhaustion_while_descending_is_not_cycling() {
    let limit = Some(ActiveSetError::IterationLimitReached);
    assert_eq!(solve(&line(2.0, 1.0), 1), (limit, None));
    assert_eq!(solve(&line(2.0, 1.0), 0), (limit, None));
    assert_eq!(solve(&line(2.0, 1.0), 2), (None, None));
}

#[test]
fn nan_objective_is_an_error_at_exhaustion() {
    // Both halves of the objective overflow, with opposite signs.
    let problem = line(1e200, 1e200);
    let error = ActiveSetError::Certificate(AegisError::NonFiniteInput);
    assert_eq!(solve(&problem, 1), (Some(error), None));
    assert_eq!(solve(&problem, 2), (None, None));
}
