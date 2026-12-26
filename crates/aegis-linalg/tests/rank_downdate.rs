use aegis_linalg::{ldlt, ldlt_damped, AegisError, Mat};

#[test]
fn downdated_solve_matches_full_refactorization() {
    let matrix = Mat {
        data: [[6.0, 2.0, 1.0], [2.0, 5.0, -1.0], [1.0, -1.0, 4.0]],
    };
    let vector = Mat {
        data: [[1.0], [-0.5], [0.75]],
    };
    let rhs = Mat {
        data: [[2.0], [-1.0], [3.0]],
    };
    let damping = 0.125;
    let mut factors = ldlt_damped(&matrix, damping).unwrap();
    let updated = matrix.rank_one_update(-1.0, &vector).unwrap();
    let expected = ldlt_damped(&updated, damping).unwrap().solve(&rhs).unwrap();

    factors.rank_one_downdate(&vector).unwrap();

    assert_eq!(factors.damping(), damping);
    let actual = factors.solve(&rhs).unwrap();
    for ([actual], [expected]) in actual.data.into_iter().zip(expected.data) {
        assert!((actual - expected).abs() < 1e-12);
    }
}

#[test]
fn singular_and_indefinite_downdates_preserve_the_factor() {
    let mut factors = ldlt(&Mat {
        data: [[2.0, 0.0], [0.0, 2.0]],
    })
    .unwrap();
    let original = factors;
    let rhs = Mat {
        data: [[4.0], [6.0]],
    };

    // The first pivot stays positive in both cases.
    for last in [1.0, 2.0] {
        let vector = Mat {
            data: [[1.0], [last]],
        };
        assert_eq!(
            factors.rank_one_downdate(&vector),
            Err(AegisError::NotPositiveDefinite)
        );
        assert_eq!(factors, original);
        assert_eq!(factors.solve(&rhs).unwrap().data, [[2.0], [3.0]]);
    }
}

#[test]
fn nonfinite_input_preserves_the_factor() {
    let mut factors = ldlt(&Mat {
        data: [[2.0, 0.0], [0.0, 2.0]],
    })
    .unwrap();
    let original = factors;

    assert_eq!(
        factors.rank_one_downdate(&Mat {
            data: [[1.0], [f64::NAN]],
        }),
        Err(AegisError::NonFiniteInput)
    );
    assert_eq!(factors, original);

    // Bad input is reported even when an earlier entry alone would be refused.
    assert_eq!(
        factors.rank_one_downdate(&Mat {
            data: [[2.0], [f64::NAN]],
        }),
        Err(AegisError::NonFiniteInput)
    );
    assert_eq!(factors, original);
}

#[test]
fn exactly_singular_downdate_is_refused_after_amplified_roundoff() {
    let mut factors = ldlt(&Mat {
        data: [[10.0, -7.0], [-7.0, 5.0]],
    })
    .unwrap();
    let original = factors;

    // The result [[9, -6], [-6, 4]] is singular, and larger scales are indefinite.
    for scale in [1.0, 1.0 + 4.0 * f64::EPSILON] {
        assert_eq!(
            factors.rank_one_downdate(&Mat {
                data: [[scale], [-scale]],
            }),
            Err(AegisError::NotPositiveDefinite)
        );
        assert_eq!(factors, original);
    }
}
