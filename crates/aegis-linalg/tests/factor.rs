use aegis_linalg::{ldlt, ldlt_damped, AegisError, Ldlt, Mat};

fn assert_reconstructs<const N: usize>(matrix: &Mat<N, N>, factors: &Ldlt<N>, eps: f64) {
    let lower = &factors.lower().data;
    let diagonal = &factors.diagonal().data;
    assert_eq!(factors.damping(), eps);
    for (row, (left, original)) in lower.iter().zip(&matrix.data).enumerate() {
        assert_eq!(left[row], 1.0);
        assert!(left[row + 1..].iter().all(|&entry| entry == 0.0));
        for (column, (right, &entry)) in lower.iter().zip(original).enumerate() {
            let mut recovered = 0.0;
            for (index, &[d]) in diagonal.iter().enumerate() {
                recovered += left[index] * right[index] * d;
            }
            let expected = if row == column { entry + eps } else { entry };
            assert!((recovered - expected).abs() < 1e-12);
        }
    }
}

#[test]
fn strict_factor_reconstructs_spd_matrix() {
    let data = [[4.0, 2.0], [2.0, 3.0]];
    let matrix = Mat { data };
    let factors = ldlt(&matrix).unwrap();
    assert_eq!(factors.lower().data[1][0], 0.5);
    assert_eq!(factors.diagonal().data, [[4.0], [2.0]]);
    assert_reconstructs(&matrix, &factors, 0.0);
}

#[test]
fn duplicate_rows_require_explicit_damping() {
    let matrix = Mat {
        data: [[1.0; 2]; 2],
    };
    assert_eq!(ldlt(&matrix), Err(AegisError::NotPositiveDefinite));

    for eps in [1e-9, 1e-6] {
        let factors = ldlt_damped(&matrix, eps).unwrap();
        assert!(factors.diagonal().data[1][0] > 0.0);
        assert_reconstructs(&matrix, &factors, eps);
    }
}

#[test]
fn rejects_damping_below_minimum() {
    let matrix = Mat { data: [[1.0]] };
    for eps in [-1.0, 0.0, 1e-10] {
        assert_eq!(
            ldlt_damped(&matrix, eps),
            Err(AegisError::NotPositiveDefinite)
        );
    }
}

#[test]
fn rejects_indefinite_matrix_and_asymmetry() {
    let indefinite = Mat {
        data: [[1.0, 2.0], [2.0, 1.0]],
    };
    let asymmetric = Mat {
        data: [[2.0, 0.5], [0.0, 2.0]],
    };
    for matrix in [indefinite, asymmetric] {
        assert_eq!(ldlt(&matrix), Err(AegisError::NotPositiveDefinite));
        assert_eq!(
            ldlt_damped(&matrix, 1e-6),
            Err(AegisError::NotPositiveDefinite)
        );
    }
}

#[test]
fn rejects_nonfinite_matrix_entries_and_damping() {
    let finite = Mat { data: [[1.0]] };
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let matrix = Mat {
            data: [[1.0, invalid], [0.0, 1.0]],
        };
        assert_eq!(ldlt(&matrix), Err(AegisError::NonFiniteInput));
        assert_eq!(ldlt_damped(&matrix, 1e-6), Err(AegisError::NonFiniteInput));
        assert_eq!(
            ldlt_damped(&finite, invalid),
            Err(AegisError::NonFiniteInput)
        );
    }
}

#[test]
fn rejects_arithmetic_overflow() {
    for leading in [f64::MIN_POSITIVE, 1.0] {
        let matrix = Mat {
            data: [[leading, f64::MAX], [f64::MAX, f64::MAX]],
        };
        assert_eq!(ldlt(&matrix), Err(AegisError::NonFiniteInput));
    }
    let large = Mat { data: [[f64::MAX]] };
    assert_eq!(
        ldlt_damped(&large, f64::MAX),
        Err(AegisError::NonFiniteInput)
    );
}

#[test]
fn later_lower_entries_include_earlier_pivot_contributions() {
    let matrix = Mat {
        data: [[2.0, 4.0, -2.0], [4.0, 11.0, 5.0], [-2.0, 5.0, 33.0]],
    };
    let factors = ldlt(&matrix).unwrap();
    assert_eq!(
        factors.lower().data,
        [[1.0, 0.0, 0.0], [2.0, 1.0, 0.0], [-1.0, 3.0, 1.0]]
    );
    assert_eq!(factors.diagonal().data, [[2.0], [3.0], [4.0]]);
    assert_reconstructs(&matrix, &factors, 0.0);
}

#[test]
fn strict_rejects_rank_deficiency_even_when_cancellation_leaves_a_positive_pivot() {
    let rank_one = Mat {
        data: [[49.0, 119.0], [119.0, 289.0]],
    };
    let dependent_row = Mat {
        data: [[3.0, 1.0, 2.0], [1.0, 1.0, 0.0], [2.0, 0.0, 2.0]],
    };
    let failures = [ldlt(&rank_one).err(), ldlt(&dependent_row).err()];
    assert_eq!(failures, [Some(AegisError::NotPositiveDefinite); 2]);
}

#[test]
fn damped_factors_reconstruct_dependent_rows() {
    let rank_one = Mat {
        data: [[49.0, 119.0], [119.0, 289.0]],
    };
    let dependent_row = Mat {
        data: [[3.0, 1.0, 2.0], [1.0, 1.0, 0.0], [2.0, 0.0, 2.0]],
    };
    let eps = 1e-6;
    assert_reconstructs(&rank_one, &ldlt_damped(&rank_one, eps).unwrap(), eps);
    assert_reconstructs(
        &dependent_row,
        &ldlt_damped(&dependent_row, eps).unwrap(),
        eps,
    );
}

#[test]
fn strict_accepts_a_tiny_uncancelled_pivot() {
    let tiny = f64::MIN_POSITIVE / 2.0;
    let matrix = Mat {
        data: [[1.0, 0.0], [0.0, tiny]],
    };
    let factors = ldlt(&matrix).unwrap();
    assert_eq!(factors.diagonal().data, [[1.0], [tiny]]);
}

#[test]
fn strict_rejects_rank_deficiency_amplified_by_coupled_pivots() {
    let matrix = Mat {
        data: [[5.0, 7.0, 1.0], [7.0, 10.0, 1.0], [1.0, 1.0, 1.0]],
    };
    assert_eq!(ldlt(&matrix), Err(AegisError::NotPositiveDefinite));
}

#[test]
fn explicit_damping_resolves_rank_deficiency_with_coupled_pivots() {
    let matrix = Mat {
        data: [[5.0, 7.0, 1.0], [7.0, 10.0, 1.0], [1.0, 1.0, 1.0]],
    };
    let eps = 1e-6;
    assert_reconstructs(&matrix, &ldlt_damped(&matrix, eps).unwrap(), eps);
}

#[test]
fn strict_rejects_rank_deficiency_at_subnormal_resolution() {
    let step = f64::from_bits(1);
    let matrix = Mat {
        data: [[2.0, 0.0, -3.0], [0.0, 2.0, -3.0], [-3.0, -3.0, 9.0]]
            .map(|row| row.map(|entry| entry * step)),
    };
    assert_eq!(ldlt(&matrix), Err(AegisError::NotPositiveDefinite));
}
