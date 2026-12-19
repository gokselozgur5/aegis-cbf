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
