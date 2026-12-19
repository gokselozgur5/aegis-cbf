use aegis_linalg::{cholesky, cholesky_solve_into, ldlt, CholeskyError, Mat};

#[test]
fn reconstructs_spd_matrix_and_matches_strict_ldlt_solve() {
    let matrix = Mat {
        data: [[4.0, 2.0], [2.0, 3.0]],
    };
    let factors = cholesky(&matrix).unwrap();
    let lower = factors.lower();
    assert_eq!(lower.data[0][1], 0.0);
    assert!(lower.data[0][0] > 0.0 && lower.data[1][1] > 0.0);
    let reconstructed = lower.matmul(&lower.transpose().unwrap()).unwrap();
    for (actual, expected) in reconstructed
        .data
        .iter()
        .flatten()
        .zip(matrix.data.iter().flatten())
    {
        assert!((actual - expected).abs() < 1e-12);
    }

    let rhs = Mat {
        data: [[2.0], [-1.0]],
    };
    let mut solution = Mat { data: [[0.0]; 2] };
    cholesky_solve_into(&matrix, &rhs, &mut solution).unwrap();
    let reference = ldlt(&matrix).unwrap().solve(&rhs).unwrap();
    let residual = matrix.matmul(&solution).unwrap();
    for row in 0..2 {
        assert!((solution.data[row][0] - reference.data[row][0]).abs() < 1e-12);
        assert!((residual.data[row][0] - rhs.data[row][0]).abs() < 1e-12);
    }
}

#[test]
fn reports_indefinite_pivot_without_overwriting_destination() {
    let matrix = Mat {
        data: [[1.0, 2.0, 0.0], [2.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
    };
    let rhs = Mat { data: [[1.0]; 3] };
    let original = Mat {
        data: [[3.0], [4.0], [5.0]],
    };
    let mut destination = original;
    assert_eq!(
        cholesky_solve_into(&matrix, &rhs, &mut destination),
        Err(CholeskyError::NonPositivePivot { index: 1 })
    );
    assert_eq!(destination, original);
}
