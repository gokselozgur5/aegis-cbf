use aegis_linalg::{AegisError, Mat};

#[test]
fn transposes_rectangular_matrices() {
    let matrix = Mat {
        data: [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
    };
    assert_eq!(
        matrix.transpose(),
        Ok(Mat {
            data: [[1.0, 4.0], [2.0, 5.0], [3.0, 6.0]],
        })
    );
    assert_eq!(
        Mat { data: [[f64::NAN]] }.transpose(),
        Err(AegisError::NonFiniteInput)
    );
}

#[test]
fn multiplies_matrices_and_column_vectors() {
    let left = Mat {
        data: [[1.0, 2.0], [3.0, 4.0]],
    };
    let vector = Mat {
        data: [[2.0], [-1.0]],
    };
    assert_eq!(
        left.matmul(&vector),
        Ok(Mat {
            data: [[0.0], [2.0]]
        })
    );
    assert_eq!(
        left.matmul(&left),
        Ok(Mat {
            data: [[7.0, 10.0], [15.0, 22.0]],
        })
    );
}

#[test]
fn rejects_non_finite_products() {
    let matrix = Mat { data: [[f64::MAX]] };
    for value in [f64::NAN, 2.0] {
        assert_eq!(
            matrix.matmul(&Mat { data: [[value]] }),
            Err(AegisError::NonFiniteInput)
        );
    }
}

#[test]
fn applies_positive_and_negative_rank_one_updates() {
    let matrix = Mat {
        data: [[1.0, 0.0], [0.0, 1.0]],
    };
    let vector = Mat {
        data: [[1.0], [-2.0]],
    };
    for (alpha, expected) in [
        (0.5, [[1.5, -1.0], [-1.0, 3.0]]),
        (-0.5, [[0.5, 1.0], [1.0, -1.0]]),
    ] {
        assert_eq!(
            matrix.rank_one_update(alpha, &vector),
            Ok(Mat { data: expected })
        );
    }
}

#[test]
fn preserves_asymmetry_when_applying_the_symmetric_update() {
    let matrix = Mat {
        data: [[1.0, 2.0], [3.0, 4.0]],
    };
    let vector = Mat {
        data: [[1.0], [1.0]],
    };
    assert_eq!(
        matrix.rank_one_update(1.0, &vector),
        Ok(Mat {
            data: [[2.0, 3.0], [4.0, 5.0]],
        })
    );
}

#[test]
fn rejects_non_finite_rank_one_updates() {
    let matrix = Mat { data: [[1.0]] };
    let vector = Mat { data: [[2.0]] };
    for (base, alpha, direction) in [
        (Mat { data: [[f64::NAN]] }, 1.0, vector),
        (matrix, f64::NAN, vector),
        (
            matrix,
            0.0,
            Mat {
                data: [[f64::INFINITY]],
            },
        ),
        (matrix, f64::MAX, vector),
    ] {
        assert_eq!(
            base.rank_one_update(alpha, &direction),
            Err(AegisError::NonFiniteInput)
        );
    }
}

#[test]
fn rejects_invalid_operands_even_when_the_product_is_empty() {
    let no_columns = Mat::<1, 0> { data: [[]] };
    let no_rows = Mat::<0, 1> { data: [] };
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let invalid = Mat { data: [[value]] };
        assert_eq!(invalid.matmul(&no_columns), Err(AegisError::NonFiniteInput));
        assert_eq!(no_rows.matmul(&invalid), Err(AegisError::NonFiniteInput));
    }
}
