use aegis_linalg::{ldlt, ldlt_damped, AegisError, ColVec, Mat};

fn assert_residual(matrix: &Mat<2, 2>, x: &ColVec<2>, rhs: &ColVec<2>, damping: f64) {
    for (row, (coefficients, &[expected])) in matrix.data.iter().zip(&rhs.data).enumerate() {
        let mut shifted = *coefficients;
        shifted[row] += damping;
        let actual = shifted[0] * x.data[0][0] + shifted[1] * x.data[1][0];
        let residual = (actual - expected).abs();
        assert!(residual < 1e-9, "row {row} residual {residual}");
    }
}

#[test]
fn solves_two_right_hand_sides_with_the_same_factors() {
    let matrix = Mat {
        data: [[4.0, 2.0], [2.0, 3.0]],
    };
    let factors = ldlt(&matrix).unwrap();
    for (rhs, expected) in [
        ([[6.0], [5.0]], [[1.0], [1.0]]),
        ([[2.0], [-1.0]], [[1.0], [-1.0]]),
    ] {
        let rhs = Mat { data: rhs };
        let solution = factors.solve(&rhs).unwrap();
        assert_eq!(solution.data, expected);
        assert_residual(&matrix, &solution, &rhs, 0.0);
    }
}

#[test]
fn solves_the_damped_duplicate_row_system() {
    let matrix = Mat {
        data: [[1.0; 2]; 2],
    };
    let rhs = Mat { data: [[2.0]; 2] };
    let eps = 1e-6;
    let solution = ldlt_damped(&matrix, eps).unwrap().solve(&rhs).unwrap();
    assert_residual(&matrix, &solution, &rhs, eps);
}

#[test]
fn rejects_nonfinite_right_hand_sides() {
    let factors = ldlt(&Mat { data: [[1.0]] }).unwrap();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let rhs = Mat { data: [[value]] };
        assert_eq!(factors.solve(&rhs), Err(AegisError::NonFiniteInput));
    }
}

#[test]
fn rejects_overflow_in_each_solve_stage() {
    let matrix = Mat {
        data: [[4.0, 8.0], [8.0, 17.0]],
    };
    let factors = ldlt(&matrix).unwrap();
    let forward = Mat {
        data: [[f64::MAX], [0.0]],
    };
    let backward = Mat {
        data: [[0.0], [f64::MAX]],
    };
    assert_eq!(factors.solve(&forward), Err(AegisError::NonFiniteInput));
    assert_eq!(factors.solve(&backward), Err(AegisError::NonFiniteInput));

    let small = Mat {
        data: [[f64::MIN_POSITIVE]],
    };
    let rhs = Mat { data: [[f64::MAX]] };
    assert_eq!(
        ldlt(&small).unwrap().solve(&rhs),
        Err(AegisError::NonFiniteInput)
    );
}
