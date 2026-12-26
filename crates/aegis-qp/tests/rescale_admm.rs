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
        let updated = AdmmPrimal::rescale_penalty(rho, &residuals, &mut next);
        assert_eq!(updated > rho, increases);
        assert!(updated != rho);
        assert!((updated * next.u.data[0][0] - before).abs() < 1e-12);
    }
}
