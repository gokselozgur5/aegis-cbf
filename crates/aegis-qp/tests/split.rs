use aegis_linalg::{AegisError, Mat};
use aegis_qp::{AdmmError, QpProblem};

#[test]
fn rejects_asymmetry_before_rounding_the_primal_matrix() {
    let scale = (1_u64 << 54) as f64;
    let problem = QpProblem {
        h: Mat {
            data: [[scale, 1.0], [0.0, scale]],
        },
        c: Mat { data: [[0.0]; 2] },
        a: Mat { data: [[1.0, 1.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    };
    assert_eq!(
        problem.factor_admm_primal(scale, 1.0),
        Err(AdmmError::LinearAlgebra(AegisError::NotPositiveDefinite))
    );
}

#[test]
fn primal_step_matches_dense_elimination_for_a_bounded_quadratic() {
    let problem = QpProblem {
        h: Mat {
            data: [[4.0, 1.0], [1.0, 3.0]],
        },
        c: Mat {
            data: [[1.0], [-2.0]],
        },
        a: Mat {
            data: [[1.0, 2.0], [-1.0, 1.0], [0.0, -1.0], [50.0, 50.0]],
        },
        b: Mat { data: [[2.0]; 4] },
        active_rows: 3,
    };
    let actual = aegis_qp::AdmmPrimal::default()
        .step(
            &problem,
            2.0,
            0.5,
            &Mat {
                data: [[2.0], [-2.0]],
            },
            &Mat {
                data: [[1.0], [-1.0], [0.0], [10.0]],
            },
            &Mat {
                data: [[0.5], [1.0], [0.0], [20.0]],
            },
        )
        .unwrap();
    // Eliminate the first variable from the expanded dense system.
    let second = (1.0 - 3.0 * 4.5 / 8.5) / (15.5 - 3.0 * 3.0 / 8.5);
    let first = (4.5 - 3.0 * second) / 8.5;
    assert!((actual.data[0][0] - first).abs() < 1e-12);
    assert!((actual.data[1][0] - second).abs() < 1e-12);
}
