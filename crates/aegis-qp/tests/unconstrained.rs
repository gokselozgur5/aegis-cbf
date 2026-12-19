use aegis_linalg::{AegisError, Mat};
use aegis_qp::QpProblem;

fn objective<const N: usize>(h: [[f64; N]; N], c: [[f64; 1]; N]) -> QpProblem<N, 0> {
    QpProblem {
        h: Mat { data: h },
        c: Mat { data: c },
        a: Mat { data: [] },
        b: Mat { data: [] },
        active_rows: 0,
    }
}

#[test]
fn recovers_non_diagonal_minimum_and_stationarity() {
    let problem = objective([[4.0, 2.0], [2.0, 3.0]], [[0.0], [4.0]]);

    let minimum = problem.unconstrained_minimum().unwrap();

    assert!((minimum.data[0][0] - 1.0).abs() < 1e-12);
    assert!((minimum.data[1][0] + 2.0).abs() < 1e-12);
    let residuals = problem.kkt_residuals(&minimum, &Mat { data: [] }).unwrap();
    assert!(residuals.stationarity < 1e-7);
}

#[test]
fn rejects_unusable_hessians_even_with_zero_gradient_at_origin() {
    for h in [
        [[1.0, 1.0], [1.0, 1.0]],
        [[1.0, 2.0], [2.0, 1.0]],
        [[2.0, 1.0], [0.0, 2.0]],
    ] {
        let problem = objective(h, [[0.0], [0.0]]);
        assert_eq!(
            problem.unconstrained_minimum(),
            Err(AegisError::NotPositiveDefinite)
        );
    }
}

#[test]
fn rejects_non_finite_objective_data_and_solve_overflow() {
    for (h, c) in [(f64::NAN, 0.0), (1.0, f64::INFINITY), (0.5, f64::MAX)] {
        assert_eq!(
            objective([[h]], [[c]]).unconstrained_minimum(),
            Err(AegisError::NonFiniteInput)
        );
    }
}

#[test]
fn rejects_finite_candidate_outside_stationarity_tolerance() {
    assert_eq!(
        objective([[49.0]], [[1e30]]).unconstrained_minimum(),
        Err(AegisError::KktResidualViolation)
    );
}

#[test]
fn minimizes_the_objective_even_when_inequalities_exclude_its_minimum() {
    let problem = QpProblem {
        h: Mat { data: [[2.0]] },
        c: Mat { data: [[-4.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[0.0]] },
        active_rows: 1,
    };

    assert_eq!(problem.unconstrained_minimum(), Ok(Mat { data: [[2.0]] }));
}
