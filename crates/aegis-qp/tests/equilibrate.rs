use aegis_linalg::{AegisError, Mat};
use aegis_qp::QpProblem;

/// Variables whose units differ by six orders of magnitude, plus a zero row.
fn problem() -> QpProblem<2, 3> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1e12]],
        },
        c: Mat {
            data: [[-2.0], [-2e6]],
        },
        a: Mat {
            data: [[1.0, 0.0], [0.0, 1e6], [0.0, 0.0]],
        },
        b: Mat {
            data: [[1.0], [1.0], [1.0]],
        },
        active_rows: 3,
    }
}

#[test]
fn balances_variables_with_powers_of_two() {
    let equilibrated = problem().equilibrate().unwrap();
    let scales = equilibrated.variable_scales();
    assert_eq!(scales, &[1.0, (-19.0_f64).exp2()]);
    for (i, row) in equilibrated.problem().h.data.iter().enumerate() {
        assert!((1.0..4.0).contains(&row[i]), "{row:?}");
    }
    assert_eq!(equilibrated.problem().c.data[0], [-2.0]);
    assert_eq!(equilibrated.problem().c.data[1], [-2e6 * scales[1]]);
}

#[test]
fn rejects_invalid_or_unrepresentable_coefficients() {
    let mut qp = problem();
    qp.active_rows = 4;
    assert_eq!(qp.equilibrate(), Err(AegisError::ActiveRowCapacityExceeded));
    let mut qp = problem();
    qp.h.data[0][0] = 1e-300;
    qp.c.data[0] = [1e300];
    assert_eq!(qp.equilibrate(), Err(AegisError::NonFiniteInput));
}

#[test]
fn balances_rows_and_leaves_zero_and_unused_rows_alone() {
    let mut qp = problem();
    qp.a.data[0] = [4096.0, 0.0];
    qp.b.data[0] = [4096.0];
    let equilibrated = qp.equilibrate().unwrap();
    assert_eq!(equilibrated.row_scales(), &[1.0 / 4096.0, 1.0, 1.0]);
    assert_eq!(equilibrated.problem().a.data[0], [1.0, 0.0]);
    assert_eq!(equilibrated.problem().b.data[0], [1.0]);
    assert_eq!(equilibrated.problem().a.data[2], [0.0, 0.0]);

    qp.active_rows = 0;
    let unused = qp.equilibrate().unwrap();
    assert_eq!(unused.row_scales(), &[1.0; 3]);
    assert_eq!(unused.problem().a.data[0], [4096.0, 0.0]);
}

#[test]
fn solves_scaled_and_certifies_in_original_units() {
    // The second case rescales a row, so its multiplier changes units too.
    for factor in [1.0, 4096.0] {
        let mut qp = problem();
        qp.a.data[0][0] *= factor;
        qp.b.data[0][0] *= factor;
        let equilibrated = qp.equilibrate().unwrap();
        let solution = equilibrated.problem().solve_active_set(32, 32).unwrap();
        let z = equilibrated.original_primal(&solution.primal).unwrap();
        let multipliers = equilibrated
            .original_multipliers(&solution.multipliers)
            .unwrap();
        assert!((z.data[0][0] - 1.0).abs() < 1e-9, "{z:?}");
        assert!((z.data[1][0] - 1e-6).abs() < 1e-15, "{z:?}");
        for ([value], expected) in multipliers.data.iter().zip([1.0 / factor, 1.0, 0.0]) {
            assert!((value - expected).abs() < 1e-7, "{multipliers:?}");
        }
        let residuals = qp.kkt_residuals(&z, &multipliers).unwrap();
        assert!(residuals.passes(), "{residuals:?}");
        assert_eq!(equilibrated.row_scales()[2], 1.0);
    }
}

#[test]
fn rejects_estimates_that_are_not_finite_in_original_units() {
    let mut qp = problem();
    qp.a.data[0] = [2.0_f64.powi(-40), 0.0];
    let equilibrated = qp.equilibrate().unwrap();
    let huge = Mat {
        data: [[f64::MAX], [0.0], [0.0]],
    };
    assert_eq!(
        equilibrated.original_multipliers(&huge),
        Err(AegisError::NonFiniteInput)
    );
    let invalid = Mat {
        data: [[f64::NAN], [0.0]],
    };
    assert_eq!(
        equilibrated.original_primal(&invalid),
        Err(AegisError::NonFiniteInput)
    );
}

#[test]
fn balances_subnormal_and_smallest_normal_diagonals() {
    let largest_subnormal = f64::from_bits((1 << 52) - 1);
    for (diagonal, power, expected) in [
        (f64::from_bits(1), 537, 1.0),
        (f64::from_bits(3), 537, 3.0),
        (largest_subnormal, 512, 4.0 - (-50.0_f64).exp2()),
        (f64::MIN_POSITIVE, 511, 1.0),
    ] {
        let mut qp = problem();
        qp.h.data[0][0] = diagonal;
        let equilibrated = qp.equilibrate().unwrap();
        let scale = equilibrated.variable_scales()[0];
        assert_eq!(scale, 2.0_f64.powi(power), "{diagonal:e}");
        assert_eq!(equilibrated.problem().h.data[0][0], expected);
    }
}

#[test]
fn refuses_subnormal_diagonals_that_overflow_their_coupling() {
    let mut qp = problem();
    let tiny = f64::from_bits(1);
    qp.h.data = [[tiny, 1.0], [1.0, tiny]];
    assert_eq!(qp.equilibrate(), Err(AegisError::NonFiniteInput));
}

#[test]
fn caps_the_scale_of_a_row_of_subnormal_coefficients() {
    let mut qp = problem();
    qp.a.data[0] = [f64::from_bits(1), 0.0];
    qp.b.data[0] = [1.0];
    let equilibrated = qp.equilibrate().unwrap();
    let cap = 2.0_f64.powi(1023);
    assert_eq!(equilibrated.row_scales()[0], cap);
    assert_eq!(equilibrated.problem().a.data[0][0], (-51.0_f64).exp2());
    assert_eq!(equilibrated.problem().b.data[0], [cap]);
}

#[test]
fn floors_the_scale_of_a_row_of_huge_coefficients() {
    for (value, power, expected) in [
        (2.0_f64.powi(1022), -1022, 1.0),
        (2.0_f64.powi(1023), -1022, 2.0),
        (f64::MAX, -1022, 3.999_999_999_999_999_6),
    ] {
        let mut qp = problem();
        qp.a.data[0] = [value, 0.0];
        let equilibrated = qp.equilibrate().unwrap();
        let scale = equilibrated.row_scales()[0];
        assert_eq!(scale, 2.0_f64.powi(power), "{value:e}");
        assert_eq!(equilibrated.problem().a.data[0][0], expected);
    }
}

#[test]
fn refuses_a_linear_term_that_overflows_under_a_subnormal_diagonal() {
    let mut qp = problem();
    qp.h.data[0][0] = f64::from_bits(1);
    qp.c.data[0] = [1e150];
    assert_eq!(qp.equilibrate(), Err(AegisError::NonFiniteInput));
}
