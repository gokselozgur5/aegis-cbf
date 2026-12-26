use aegis_linalg::{ldlt, ldlt_damped, AegisError, Ldlt, Mat};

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

// Small deterministic generator for integers in [-9, 9].
fn integer(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    ((*state >> 33) % 19) as f64 - 9.0
}

// For A = B B^T + C C^T, removing every column of C and then one column of B
// leaves an exactly singular matrix. Integer entries make A exact.
fn refuse_random_singular_downdates<const N: usize>(state: &mut u64) {
    for trial in 0..4000 {
        let b: [[f64; N]; N] = core::array::from_fn(|_| core::array::from_fn(|_| integer(state)));
        let extra: [f64; N] = core::array::from_fn(|_| 100.0 * integer(state));
        let earlier = trial % 2 == 1;
        let data: [[f64; N]; N] = core::array::from_fn(|i| {
            core::array::from_fn(|j| {
                let gram: f64 = (0..N).map(|k| b[i][k] * b[j][k]).sum();
                gram + if earlier { extra[i] * extra[j] } else { 0.0 }
            })
        });
        let Ok(mut factors) = ldlt(&Mat { data }) else {
            continue;
        };
        if earlier {
            let removed = Mat {
                data: core::array::from_fn(|i| [extra[i]]),
            };
            if factors.rank_one_downdate(&removed).is_err() {
                continue;
            }
        }
        let original = factors;
        let column = Mat {
            data: core::array::from_fn(|i| [b[i][trial % N]]),
        };
        assert_eq!(
            factors.rank_one_downdate(&column),
            Err(AegisError::NotPositiveDefinite),
            "N = {N}, trial = {trial}, A = {data:?}, v = {column:?}"
        );
        assert_eq!(factors, original);
    }
}

#[test]
fn random_exactly_singular_downdates_are_refused() {
    let mut state = 80;
    refuse_random_singular_downdates::<2>(&mut state);
    refuse_random_singular_downdates::<3>(&mut state);
    refuse_random_singular_downdates::<4>(&mut state);
    refuse_random_singular_downdates::<5>(&mut state);
    refuse_random_singular_downdates::<6>(&mut state);
    refuse_random_singular_downdates::<7>(&mut state);
    refuse_random_singular_downdates::<8>(&mut state);
}

// Factors B B^T plus 1024 integer outer products, then removes each product.
// The last eight are large, so their roundoff stays in a much smaller result.
fn chained<const N: usize>(b: &[[f64; N]; N], state: &mut u64) -> Option<Ldlt<N>> {
    let columns: [[f64; N]; 1024] = core::array::from_fn(|k| {
        let size = if k < 1016 { 1.0 } else { 1000.0 };
        core::array::from_fn(|_| size * integer(state))
    });
    let gram: [[f64; N]; N] =
        core::array::from_fn(|i| core::array::from_fn(|j| (0..N).map(|k| b[i][k] * b[j][k]).sum()));
    // A singular B would make the removals themselves lose definiteness.
    ldlt(&Mat { data: gram }).ok()?;
    let data = core::array::from_fn(|i| {
        core::array::from_fn(|j| gram[i][j] + columns.iter().map(|c| c[i] * c[j]).sum::<f64>())
    });
    let mut factors = ldlt(&Mat { data }).ok()?;
    for column in columns {
        let vector = Mat {
            data: core::array::from_fn(|i| [column[i]]),
        };
        factors.rank_one_downdate(&vector).unwrap();
    }
    Some(factors)
}

#[test]
fn small_downdate_is_accepted_after_a_long_chain() {
    let identity = Mat {
        data: [[1.0, 0.0], [0.0, 1.0]],
    };
    let mut factors = chained(&identity.data, &mut 292).unwrap();
    let vector = Mat {
        data: [[0.5], [-0.25]],
    };
    let rhs = Mat {
        data: [[2.0], [-1.0]],
    };
    let updated = identity.rank_one_update(-1.0, &vector).unwrap();
    let expected = ldlt(&updated).unwrap().solve(&rhs).unwrap();

    factors.rank_one_downdate(&vector).unwrap();

    let actual = factors.solve(&rhs).unwrap();
    for ([actual], [expected]) in actual.data.into_iter().zip(expected.data) {
        assert!((actual - expected).abs() < 1e-5);
    }
}

fn refuse_singular_after_chain<const N: usize>(trials: usize) {
    let mut state = 292;
    for trial in 0..trials {
        let b: [[f64; N]; N] =
            core::array::from_fn(|_| core::array::from_fn(|_| integer(&mut state)));
        let Some(mut factors) = chained(&b, &mut state) else {
            continue;
        };
        let original = factors;
        let rhs = Mat { data: [[1.0]; N] };
        let solution = original.solve(&rhs).unwrap();
        let column = Mat {
            data: core::array::from_fn(|i| [b[i][trial % N]]),
        };
        assert_eq!(
            factors.rank_one_downdate(&column),
            Err(AegisError::NotPositiveDefinite),
            "N = {N}, trial = {trial}, B = {b:?}"
        );
        assert_eq!(factors, original);
        assert_eq!(factors.solve(&rhs).unwrap(), solution);
    }
}

#[test]
fn singular_downdates_are_refused_after_a_long_chain() {
    refuse_singular_after_chain::<2>(1500);
    refuse_singular_after_chain::<3>(600);
}
