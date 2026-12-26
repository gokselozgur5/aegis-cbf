use aegis_linalg::Mat;
use aegis_qp::{AdmmBounds, AdmmIterates, AdmmPrimal, QpProblem};

fn col(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn setup() -> (QpProblem<1, 1>, AdmmBounds<1>, AdmmIterates<1, 1>) {
    let problem = QpProblem {
        h: col(2.0),
        c: col(-3.0),
        a: col(2.0),
        b: col(1.0),
        active_rows: 1,
    };
    let bounds = AdmmBounds {
        lower: col(f64::NEG_INFINITY),
        upper: problem.b,
    };
    let zero = AdmmIterates {
        x: col(0.0),
        z: col(0.0),
        u: col(0.0),
    };
    (problem, bounds, zero)
}

#[test]
fn penalty_changes_keep_the_unscaled_multiplier() {
    let (problem, bounds, mut start) = setup();
    start.z = col(3.0);
    for (rho, increases) in [(1e-3, true), (100.0, false)] {
        let mut solver = AdmmPrimal::default();
        let mut next = solver
            .step_projected(&problem, &bounds, rho, 0.5, &start)
            .unwrap();
        let residuals = problem.admm_residuals(rho, &start, &next).unwrap();
        let (mut large, mut small) = (residuals.primal, residuals.dual);
        if !increases {
            std::mem::swap(&mut large, &mut small);
        }
        assert!(large >= 10.0 * small);
        let before = rho * next.u.data[0][0];
        assert!(before != 0.0);
        let updated = AdmmPrimal::rescale_penalty(rho, &residuals, &mut next, problem.active_rows);
        assert_eq!(updated > rho, increases);
        assert!(updated != rho);
        assert!((updated * next.u.data[0][0] - before).abs() < 1e-12);
    }
}

#[test]
fn adaptive_solve_reaches_the_fixed_penalty_solution() {
    let (problem, bounds, zero) = setup();
    for rho in [1e-3, 100.0] {
        let fixed = AdmmPrimal::default()
            .solve(&problem, &bounds, (rho, 0.5), 1e-8, 100_000, zero)
            .unwrap();
        let (adaptive, updated) = AdmmPrimal::default()
            .solve_adaptive(
                &problem,
                &bounds,
                (rho, 0.5),
                (1e-8, 100_000),
                (1, 32),
                zero,
            )
            .unwrap();
        assert!(updated != rho);
        let (x, expected) = (adaptive.iterates.x.data[0][0], fixed.iterates.x.data[0][0]);
        assert!((x - expected).abs() < 1e-6);
    }
}

#[test]
fn refactorizations_stop_at_the_configured_limit() {
    let (problem, bounds, zero) = setup();
    let count = |limit| {
        let mut solver = AdmmPrimal::default();
        solver.factor(&problem, 1e-3, 0.5).unwrap();
        let initial = solver.factorizations();
        solver
            .solve_adaptive(
                &problem,
                &bounds,
                (1e-3, 0.5),
                (1e-8, 100_000),
                (1, limit),
                zero,
            )
            .unwrap();
        solver.factorizations() - initial
    };
    assert!(count(usize::MAX) >= 5);
    assert_eq!(count(2), 2);
    assert_eq!(count(0), 0);
}

#[test]
fn penalty_changes_leave_unused_rows_alone() {
    let problem = QpProblem {
        h: col(2.0),
        c: col(-3.0),
        a: Mat {
            data: [[2.0], [0.0]],
        },
        b: Mat {
            data: [[1.0], [0.0]],
        },
        active_rows: 1,
    };
    let bounds = AdmmBounds {
        lower: Mat {
            data: [[f64::NEG_INFINITY], [0.0]],
        },
        upper: problem.b,
    };
    for unused in [7.0, 1e308] {
        let initial = AdmmIterates {
            x: col(0.0),
            z: Mat { data: [[0.0]; 2] },
            u: Mat {
                data: [[0.0], [unused]],
            },
        };
        let (solution, rho) = AdmmPrimal::default()
            .solve_adaptive(
                &problem,
                &bounds,
                (100.0, 0.5),
                (1e-8, 100_000),
                (1, 32),
                initial,
            )
            .unwrap();
        assert!(rho != 100.0);
        assert_eq!(solution.iterates.u.data[1][0], unused);
    }
}
