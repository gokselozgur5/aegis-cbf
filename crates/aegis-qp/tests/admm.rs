use aegis_linalg::Mat;
use aegis_qp::{AdmmBounds, AdmmIterates, AdmmPrimal, QpProblem};

fn col(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

#[test]
fn stops_only_when_both_residuals_meet_tolerance() {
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
    let initial = AdmmIterates {
        x: col(0.0),
        z: col(0.0),
        u: col(0.0),
    };
    let (mut x, mut z, mut u) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut saw_one = false;
    let mut expected = None;
    for iterations in 1..=32 {
        let z_prev = z;
        x = (0.5 * x + 3.0 + 6.0 * z - 6.0 * u) / 14.5;
        z = (2.0 * x + u).min(1.0);
        u += 2.0 * x - z;
        let (primal, dual) = ((2.0 * x - z).abs(), (6.0 * (z - z_prev)).abs());
        saw_one |= (primal <= 1e-6) != (dual <= 1e-6);
        if primal <= 1e-6 && dual <= 1e-6 {
            expected = Some((iterations, primal, dual, x, z, u));
            break;
        }
    }
    let (iterations, primal, dual, x, _, _) = expected.expect("converges");
    assert!(saw_one);
    let solution = AdmmPrimal::default()
        .solve(&problem, &bounds, (3.0, 0.5), 1e-6, 32, initial)
        .unwrap();
    assert_eq!(solution.iterations, iterations);
    assert!((solution.iterates.x.data[0][0] - x).abs() < 1e-12);
    assert!((solution.residuals.primal - primal).abs() < 1e-12);
    assert!((solution.residuals.dual - dual).abs() < 1e-12);
}

#[test]
fn reports_iteration_limit_when_one_residual_remains_large() {
    use aegis_qp::AdmmSolveError;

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
    let initial = AdmmIterates {
        x: col(0.0),
        z: col(0.0),
        u: col(0.0),
    };
    let x: f64 = (0.5 * 0.0 + 3.0 + 6.0 * 0.0 - 6.0 * 0.0) / 14.5;
    let z = (2.0 * x + 0.0).min(1.0);
    let primal = (2.0 * x - z).abs();
    let dual = (6.0 * (z - 0.0)).abs();
    assert!(primal <= 1e-6);
    assert!(dual > 1e-6);
    match AdmmPrimal::default().solve(&problem, &bounds, (3.0, 0.5), 1e-6, 1, initial) {
        Err(AdmmSolveError::IterationLimitReached { residuals }) => {
            assert!((residuals.primal - primal).abs() < 1e-12);
            assert!((residuals.dual - dual).abs() < 1e-12);
            assert!(residuals.dual > 1e-6);
        }
        other => panic!("expected iteration limit, got {other:?}"),
    }
}
