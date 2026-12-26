use aegis_linalg::{AegisError, Mat};
use aegis_qp::{ActiveSetError, ActiveSetWorkspace, CycleReport, QpProblem};

type Outcome = (Option<ActiveSetError>, Option<CycleReport>);

fn solve<const N: usize, const M: usize>(problem: &QpProblem<N, M>, max_iter: usize) -> Outcome {
    solve_with(problem, 4, max_iter)
}

fn solve_with<const N: usize, const M: usize>(
    problem: &QpProblem<N, M>,
    phase_one_budget: usize,
    max_iter: usize,
) -> Outcome {
    let mut cycle = Some(CycleReport {
        step: 9,
        first_visit: 9,
    });
    let mut workspace = ActiveSetWorkspace::new();
    let result = problem.solve_active_set_with_trace_and_cycle_in(
        phase_one_budget,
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
fn descent_hidden_by_a_large_objective_is_not_cycling() {
    // Near 5e17 adjacent values are 64 apart; the second transition gains 2.
    let problem = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[0.0], [-2.0]],
        },
        a: Mat {
            data: [[-1.0, 0.0]],
        },
        b: Mat { data: [[-1e9]] },
        active_rows: 1,
    };
    let limit = Some(ActiveSetError::IterationLimitReached);
    assert_eq!(solve_with(&problem, 8, 2), (limit, None));
    assert_eq!(solve_with(&problem, 8, 3), (None, None));
    let solution = problem.solve_active_set(8, 3).unwrap();
    assert_eq!(solution.primal.data, [[1e9], [2.0]]);
}

#[test]
fn nan_objective_is_an_error_at_exhaustion() {
    // One step to (4, -1) * d, whose two change terms overflow with opposite signs.
    let d = 2.0_f64.powi(664);
    let problem = QpProblem {
        h: Mat {
            data: [[4.0, 2.0], [2.0, 5.0]],
        },
        c: Mat {
            data: [[-14.0 * d], [-3.0 * d]],
        },
        a: Mat { data: [[1.0, 0.0]] },
        b: Mat { data: [[1e300]] },
        active_rows: 1,
    };
    let error = ActiveSetError::Certificate(AegisError::NonFiniteInput);
    assert_eq!(solve(&problem, 1), (Some(error), None));
    assert_eq!(solve(&problem, 2), (None, None));
}

#[test]
fn small_descent_after_long_travel_is_not_cycling() {
    // The first transition gains about 3.75e17; the second gains 0.5.
    let problem = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-1e9], [-2.0]],
        },
        a: Mat { data: [[1.0, 0.0]] },
        b: Mat { data: [[5e8]] },
        active_rows: 1,
    };
    let limit = Some(ActiveSetError::IterationLimitReached);
    assert_eq!(solve_with(&problem, 8, 2), (limit, None));
    assert_eq!(solve_with(&problem, 8, 3), (None, None));
    let solution = problem.solve_active_set(8, 3).unwrap();
    assert_eq!(solution.primal.data, [[5e8], [2.0]]);
}

/// Two copies of one face over the leading coordinates, then sixteen single bounds.
fn window_problem(h: [f64; 2], c: [f64; 2], bound: f64) -> QpProblem<18, 18> {
    let mut problem = QpProblem::<18, 18> {
        h: Mat {
            data: [[0.0; 18]; 18],
        },
        c: Mat {
            data: [[-64.0]; 18],
        },
        a: Mat {
            data: [[0.0; 18]; 18],
        },
        b: Mat {
            data: [[bound]; 18],
        },
        active_rows: 18,
    };
    for i in 0..18 {
        problem.h.data[i][i] = 1.0;
        if i < 2 {
            problem.h.data[i][i] = h[i];
            problem.c.data[i] = [c[i]];
            problem.a.data[i][..2].fill(1.0);
        } else {
            problem.a.data[i][i] = 1.0;
            problem.b.data[i] = [(i - 1) as f64];
        }
    }
    problem
}

#[test]
fn stall_after_the_window_rotates_keeps_step_numbers() {
    // Sixteen bounds are met first, then two copies of one face stall.
    let problem = window_problem([3.0; 2], [-1e8; 2], 1e8 / 3.0);
    let report = CycleReport {
        step: 17,
        first_visit: 16,
    };
    let limit = Some(ActiveSetError::IterationLimitReached);
    assert_eq!(solve(&problem, 17), (limit, None));
    assert_eq!(solve(&problem, 18), (limit, Some(report)));
}

#[test]
fn full_window_forgets_the_oldest_visit_first() {
    // The revisited set is not the newest one, so its slot shows which was dropped.
    let problem = window_problem([1.0, 3.0], [-2e8, -1e8], 2e7);
    let report = CycleReport {
        step: 19,
        first_visit: 17,
    };
    let limit = Some(ActiveSetError::IterationLimitReached);
    assert_eq!(solve(&problem, 19), (limit, None));
    assert_eq!(solve(&problem, 20), (limit, Some(report)));
}
