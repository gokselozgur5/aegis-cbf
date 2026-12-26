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
