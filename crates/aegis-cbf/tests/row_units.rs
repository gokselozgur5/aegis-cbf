use aegis_cbf::row_units::{normalize_row, RowError, UnitRow};
use aegis_linalg::Mat;

// Powers of two, so every scaled input is exact.
const SCALES: [f64; 3] = [1.0, 4.0, 0.25];

fn scaled(factor: f64) -> UnitRow<2> {
    let a = Mat {
        data: [[3.0 * factor, 4.0 * factor]],
    };
    normalize_row(&a, 10.0 * factor).unwrap()
}

#[test]
fn positive_scaling_keeps_the_admissible_set() {
    for factor in SCALES {
        let unit = scaled(factor);
        assert_eq!(unit.a.data, [[0.6, 0.8]]);
        assert_eq!(unit.b, 2.0);
        assert_eq!(unit.scale, 5.0 * factor);
    }
}

#[test]
fn residuals_return_to_the_units_of_each_scaled_row() {
    for (factor, original) in SCALES.into_iter().zip([2.5, 10.0, 0.625]) {
        assert_eq!(scaled(factor).original_residual(0.5), Ok(original));
    }
    let unit = scaled(4.0);
    assert_eq!(
        unit.original_residual(f64::NAN),
        Err(RowError::NonFiniteInput)
    );
    assert_eq!(unit.original_residual(f64::MAX), Err(RowError::Overflow));
}

fn failure(a: [f64; 2], b: f64) -> RowError {
    normalize_row(&Mat { data: [a] }, b).unwrap_err()
}

#[test]
fn a_row_without_a_finite_unit_form_is_an_error() {
    assert_eq!(failure([0.0, -0.0], 10.0), RowError::ZeroRow);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(failure([bad, 4.0], 10.0), RowError::NonFiniteInput);
        assert_eq!(failure([3.0, bad], 10.0), RowError::NonFiniteInput);
        assert_eq!(failure([3.0, 4.0], bad), RowError::NonFiniteInput);
    }
    assert_eq!(failure([f64::MAX, f64::MAX], 1.0), RowError::Overflow);
    assert_eq!(
        failure([f64::MIN_POSITIVE, 0.0], f64::MAX),
        RowError::Overflow
    );
}

#[test]
fn extreme_finite_rows_still_have_unit_norm() {
    for size in [f64::from_bits(1), 1e-200, 1e200] {
        let unit = normalize_row(
            &Mat {
                data: [[size, 0.0]],
            },
            0.0,
        )
        .unwrap();
        assert_eq!((unit.a.data, unit.scale), ([[1.0, 0.0]], size));
    }
}

#[test]
fn scaling_that_loses_the_row_is_an_error() {
    let tiny = f64::from_bits(1);
    assert_eq!(failure([tiny, tiny], 10.0 * tiny), RowError::PrecisionLoss);
    assert_eq!(failure([1e200, 1e-200], 1.0), RowError::PrecisionLoss);
    assert_eq!(failure([1e200, 0.0], -1e-200), RowError::PrecisionLoss);
    let unit = normalize_row(
        &Mat {
            data: [[1e-200, 0.0]],
        },
        0.0,
    )
    .unwrap();
    assert_eq!(
        unit.original_residual(-1e-200),
        Err(RowError::PrecisionLoss)
    );
    assert_eq!(unit.original_residual(0.0), Ok(0.0));
}
