use aegis_envelopes::share::{allocate, PairShare, ShareError};

#[test]
fn equal_asymmetric_and_endpoint_allocations_sum_to_one() {
    let cases = [
        (1.0, 1.0, 0.5, 0.5),
        (3.0, 1.0, 0.75, 0.25),
        (1.0, 0.0, 1.0, 0.0),
        (0.0, 1.0, 0.0, 1.0),
        (f64::MAX, f64::MAX, 0.5, 0.5),
    ];
    for (weight_i, weight_j, gamma_ij, gamma_ji) in cases {
        let share = allocate(weight_i, weight_j).unwrap();
        assert_eq!(share, PairShare { gamma_ij, gamma_ji });
        assert_eq!(share.gamma_ij + share.gamma_ji, 1.0);
    }
}

#[test]
fn rejects_invalid_weights_and_reverses_symmetrically() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(allocate(value, 1.0), Err(ShareError::NonFiniteWeight));
        assert_eq!(allocate(1.0, value), Err(ShareError::NonFiniteWeight));
    }
    assert_eq!(allocate(-1.0, 1.0), Err(ShareError::NegativeWeight));
    assert_eq!(allocate(1.0, -0.5), Err(ShareError::NegativeWeight));
    assert_eq!(allocate(0.0, 0.0), Err(ShareError::ZeroTotal));

    let forward = allocate(3.0, 1.0).unwrap();
    let reverse = allocate(1.0, 3.0).unwrap();
    assert_eq!(forward.gamma_ij, reverse.gamma_ji);
    assert_eq!(forward.gamma_ji, reverse.gamma_ij);
}
