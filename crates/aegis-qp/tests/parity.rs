use aegis_linalg::Mat;
use aegis_qp::{
    ActiveSetError, AdmmBounds, AdmmIterates, AdmmPrimal, AdmmSolveError, QpProblem,
};

const SEED: u32 = 0x5041_5231;

fn sample(state: &mut u32) -> f64 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (f64::from(*state >> 28) - 8.0) / 4.0
}

fn seeded_problem(state: &mut u32) -> QpProblem<2, 3> {
    let off = 0.25 * sample(state);
    let h00 = 3.0 + sample(state).abs();
    let h11 = 3.0 + sample(state).abs();
    let row = |state: &mut u32| {
        let value = [sample(state), sample(state)];
        if value[0].abs() + value[1].abs() < 0.5 {
            [1.0, 0.0]
        } else {
            value
        }
    };
    QpProblem {
        h: Mat {
            data: [[h00, off], [off, h11]],
        },
        c: Mat {
            data: [[sample(state)], [sample(state)]],
        },
        a: Mat {
            data: [row(state), row(state), row(state)],
        },
        b: Mat {
            data: [[2.0], [2.5], [3.0]],
        },
        active_rows: 3,
    }
}

fn inequality_bounds(problem: &QpProblem<2, 3>) -> AdmmBounds<3> {
    AdmmBounds {
        lower: Mat {
            data: [[f64::NEG_INFINITY]; 3],
        },
        upper: problem.b,
    }
}

fn zero_start() -> AdmmIterates<2, 3> {
    AdmmIterates {
        x: Mat { data: [[0.0]; 2] },
        z: Mat { data: [[0.0]; 3] },
        u: Mat { data: [[0.0]; 3] },
    }
}

fn objective(problem: &QpProblem<2, 3>, x: &Mat<2, 1>) -> f64 {
    let (x0, x1) = (x.data[0][0], x.data[1][0]);
    let h = problem.h.data;
    let quad = h[0][0] * x0 * x0 + 2.0 * h[0][1] * x0 * x1 + h[1][1] * x1 * x1;
    0.5 * quad + problem.c.data[0][0] * x0 + problem.c.data[1][0] * x1
}

#[test]
fn seeded_problems_agree_with_active_set() {
    let mut state = SEED;
    for case in 0..16 {
        let problem = seeded_problem(&mut state);
        let reference = match problem.solve_active_set(0, 16) {
            Ok(solution) => solution,
            Err(ActiveSetError::FeasibleStart(error)) => panic!(
                "seed {SEED:#010x}, first failing case {case}: infeasible {error:?}"
            ),
            Err(ActiveSetError::IterationLimitReached) => panic!(
                "seed {SEED:#010x}, first failing case {case}: active-set exhausted"
            ),
            Err(error) => panic!("seed {SEED:#010x}, first failing case {case}: {error:?}"),
        };
        let solved = AdmmPrimal::default().solve(
            &problem,
            &inequality_bounds(&problem),
            (1.0, 1.0),
            1e-6,
            2_000,
            zero_start(),
        );
        let solution = match solved {
            Ok(solution) => solution,
            Err(AdmmSolveError::IterationLimitReached { residuals }) => panic!(
                "seed {SEED:#010x}, first failing case {case}: exhausted {residuals:?}"
            ),
            Err(error) => panic!("seed {SEED:#010x}, first failing case {case}: {error:?}"),
        };
        let dx = solution.iterates.x.data[0][0] - reference.primal.data[0][0];
        let dy = solution.iterates.x.data[1][0] - reference.primal.data[1][0];
        let cost = (objective(&problem, &solution.iterates.x)
            - objective(&problem, &reference.primal))
            .abs();
        assert!(
            dx.abs().max(dy.abs()) <= 1e-5 && cost <= 1e-5,
            "seed {SEED:#010x}, first failing case {case}: {problem:?} residuals {:?}",
            solution.residuals
        );
    }
}

#[test]
fn reports_both_admm_residuals_on_converged_runs() {
    let mut state = SEED;
    let problem = seeded_problem(&mut state);
    let solution = AdmmPrimal::default()
        .solve(
            &problem,
            &inequality_bounds(&problem),
            (1.0, 1.0),
            1e-6,
            2_000,
            zero_start(),
        )
        .expect("converged");
    assert!(
        solution.residuals.primal.is_finite() && solution.residuals.dual.is_finite(),
        "residuals {:?}",
        solution.residuals
    );
    assert!(
        solution.residuals.meets(1e-6),
        "converged residuals {:?}",
        solution.residuals
    );
}

#[test]
fn separates_infeasible_and_exhausted_runs() {
    let slow = QpProblem {
        h: Mat { data: [[2.0]] },
        c: Mat { data: [[-3.0]] },
        a: Mat { data: [[2.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    };
    let bounds = AdmmBounds {
        lower: Mat {
            data: [[f64::NEG_INFINITY]],
        },
        upper: slow.b,
    };
    let initial = AdmmIterates {
        x: Mat { data: [[0.0]] },
        z: Mat { data: [[0.0]] },
        u: Mat { data: [[0.0]] },
    };
    match AdmmPrimal::default().solve(&slow, &bounds, (3.0, 0.5), 1e-6, 1, initial) {
        Err(AdmmSolveError::IterationLimitReached { residuals }) => {
            assert!(residuals.primal.is_finite() && residuals.dual.is_finite());
        }
        other => panic!("expected exhausted run, got {other:?}"),
    }

    let infeasible = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[0.0], [0.0]],
        },
        a: Mat {
            data: [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0]],
        },
        b: Mat {
            data: [[1.0], [-2.0], [1.0]],
        },
        active_rows: 3,
    };
    match infeasible.solve_active_set(8, 16) {
        Err(ActiveSetError::FeasibleStart(_)) => {}
        other => panic!("expected infeasible run, got {other:?}"),
    }
}
