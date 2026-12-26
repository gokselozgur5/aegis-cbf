use aegis_linalg::Mat;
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
