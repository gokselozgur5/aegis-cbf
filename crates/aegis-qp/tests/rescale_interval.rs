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
fn updates_happen_only_at_interval_boundaries() {
    let (problem, bounds, zero) = setup();
    let run = |interval| {
        let mut solver = AdmmPrimal::default();
        solver.factor(&problem, 1e-3, 0.5).unwrap();
        let initial = solver.factorizations();
        let (solution, rho) = solver
            .solve_adaptive(
                &problem,
                &bounds,
                (1e-3, 0.5),
                (1e-8, 100_000),
                (interval, usize::MAX),
                zero,
            )
            .unwrap();
        (solution, rho, solver.factorizations() - initial)
    };

    let (solution, _, updates) = run(5);
    assert!(updates > 0);
    assert!(updates <= solution.iterations / 5);

    let fixed = AdmmPrimal::default()
        .solve(&problem, &bounds, (1e-3, 0.5), 1e-8, 100_000, zero)
        .unwrap();
    let (solution, rho, updates) = run(0);
    assert_eq!(updates, 0);
    assert_eq!(rho, 1e-3);
    assert_eq!(solution, fixed);
}
