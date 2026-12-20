use aegis_linalg::Mat;
use aegis_qp::QpProblem;

fn scalar_qp() -> QpProblem<1, 1> {
    QpProblem {
        h: Mat { data: [[2.0]] },
        c: Mat { data: [[-4.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    }
}

fn primal_objective(z: f64) -> f64 {
    0.5 * 2.0 * z * z - 4.0 * z
}

fn dual_value(lambda: f64) -> f64 {
    let z = (4.0 - lambda) / 2.0;
    primal_objective(z) + lambda * (z - 1.0)
}

#[test]
fn strictly_feasible_qp_matches_independent_dual_value() {
    let problem = scalar_qp();
    let origin = 0.0;
    assert!(problem.a.data[0][0] * origin < problem.b.data[0][0]);

    let independent_dual = dual_value(2.0);
    assert_eq!(independent_dual, -3.0);

    let solution = problem.solve_active_set(0, 2).unwrap();
    let z = solution.primal.data[0][0];
    let lambda = solution.multipliers.data[0][0];
    assert!((z - 1.0).abs() < 1e-14);
    assert!((lambda - 2.0).abs() < 1e-14);
    assert!((primal_objective(z) - independent_dual).abs() < 1e-14);
    assert!((dual_value(lambda) - independent_dual).abs() < 1e-14);
    assert!(solution.residuals.passes());
}

#[test]
fn perturbed_dual_weight_cannot_certify_from_primal_residual() {
    let problem = scalar_qp();
    let primal = Mat { data: [[1.0]] };
    let certified = problem
        .kkt_residuals(&primal, &Mat { data: [[2.0]] })
        .unwrap();
    assert!(certified.primal_violation < 1e-7);
    assert!(certified.passes());

    let perturbed = problem
        .kkt_residuals(&primal, &Mat { data: [[3.0]] })
        .unwrap();
    assert!(perturbed.primal_violation < 1e-7);
    assert!(perturbed.stationarity >= 1e-7);
    assert!(!perturbed.passes());
    assert!((primal_objective(1.0) - dual_value(3.0)).abs() > 1e-7);
}
