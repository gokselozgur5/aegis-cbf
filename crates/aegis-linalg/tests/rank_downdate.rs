use aegis_linalg::{ldlt_damped, Mat};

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
