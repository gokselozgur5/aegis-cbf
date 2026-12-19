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
