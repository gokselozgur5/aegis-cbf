use aegis_envelopes::share::{allocate, PairShare, ShareError};

fn assert_bit_exact_swap(weight_i: f64, weight_j: f64) {
    let forward = allocate(weight_i, weight_j).unwrap();
    let reverse = allocate(weight_j, weight_i).unwrap();
    assert_eq!(forward.gamma_ij, reverse.gamma_ji);
    assert_eq!(forward.gamma_ji, reverse.gamma_ij);
}

#[test]
fn unequal_positive_weights_swap_with_the_body_ordering() {
    assert_eq!(
        allocate(3.0, 1.0),
        Ok(PairShare {
            gamma_ij: 0.75,
            gamma_ji: 0.25,
        })
    );
    assert_eq!(
        allocate(1.0, 3.0),
        Ok(PairShare {
            gamma_ij: 0.25,
            gamma_ji: 0.75,
        })
    );

    let forward = allocate(1.0, 2.0).unwrap();
    let reverse = allocate(2.0, 1.0).unwrap();
    assert_eq!(forward.gamma_ij, reverse.gamma_ji);
    assert_eq!(forward.gamma_ji, reverse.gamma_ij);
    assert_ne!(forward.gamma_ji, 1.0 - forward.gamma_ij);

    for (weight_i, weight_j) in [(1.0, 9.0), (9.0, 1.0), (1.0, 45.0), (45.0, 1.0)] {
        let share = allocate(weight_i, weight_j).unwrap();
        assert!((share.gamma_ij + share.gamma_ji - 1.0).abs() <= f64::EPSILON);
        assert_bit_exact_swap(weight_i, weight_j);
    }
}

#[test]
fn zero_total_fallback_and_extreme_ratios_keep_the_sum_invariant() {
    assert_eq!(allocate(0.0, 0.0), Err(ShareError::ZeroTotal));
    assert_eq!(allocate(-0.0, -0.0), Err(ShareError::ZeroTotal));
    assert_eq!(
        allocate(1.0, 0.0),
        Ok(PairShare {
            gamma_ij: 1.0,
            gamma_ji: 0.0,
        })
    );
    assert_eq!(
        allocate(0.0, 1.0),
        Ok(PairShare {
            gamma_ij: 0.0,
            gamma_ji: 1.0,
        })
    );

    let share = allocate(1.0, 1e-20).unwrap();
    assert_eq!(share.gamma_ij, 1.0);
    assert_eq!(share.gamma_ji, 1e-20);
    assert!(share.gamma_ji > 0.0);
    assert!((share.gamma_ij + share.gamma_ji - 1.0).abs() <= f64::EPSILON);
    assert_bit_exact_swap(1.0, 1e-20);
    assert_eq!(allocate(1.0, 5e-324).unwrap().gamma_ji, 5e-324);

    let share = allocate(1e308, 1e-308).unwrap();
    assert_eq!(
        share,
        PairShare {
            gamma_ij: 1.0,
            gamma_ji: 0.0,
        }
    );
    assert_eq!(share.gamma_ij + share.gamma_ji, 1.0);
    assert_eq!(
        allocate(1e-308, 1e308).unwrap(),
        PairShare {
            gamma_ij: 0.0,
            gamma_ji: 1.0,
        }
    );
    assert_bit_exact_swap(1e308, 1e-308);
    assert_eq!(
        allocate(f64::MAX, f64::MIN_POSITIVE).unwrap(),
        PairShare {
            gamma_ij: 1.0,
            gamma_ji: 0.0,
        }
    );

    let share = allocate(f64::MAX, 1.0).unwrap();
    assert!(share.gamma_ij.is_finite() && share.gamma_ji.is_finite());
    assert!((share.gamma_ij + share.gamma_ji - 1.0).abs() <= f64::EPSILON);
    assert_eq!(
        allocate(f64::INFINITY, 1.0),
        Err(ShareError::NonFiniteWeight)
    );
    assert_eq!(allocate(1.0, f64::NAN), Err(ShareError::NonFiniteWeight));
    assert_eq!(allocate(-1.0, 1.0), Err(ShareError::NegativeWeight));
    assert_eq!(
        allocate(2.0, 2.0),
        Ok(PairShare {
            gamma_ij: 0.5,
            gamma_ji: 0.5,
        })
    );
}
