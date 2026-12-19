use aegis_linalg::{ColVec, Mat};
use aegis_qp::{QpProblem, WarmStartError};

fn primal(x: f64, y: f64) -> ColVec<2> {
    Mat { data: [[x], [y]] }
}

fn problem() -> QpProblem<2, 4> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: primal(0.0, 0.0),
        a: Mat {
            data: [[1e-200, 0.0], [1e200, 1e200], [2.0, 0.0], [0.0, 0.0]],
        },
        b: Mat {
            data: [[0.0], [0.0], [0.0], [-1.0]],
        },
        active_rows: 3,
    }
}

#[test]
fn accepts_scaled_independent_rows_and_empty_selection() {
    let qp = problem();
    for rows in [&[0, 1][..], &[1, 0], &[]] {
        assert_eq!(
            qp.validate_warm_start(&primal(0.0, 0.0), rows, 0.0, 1e-9),
            Ok(())
        );
    }
}

#[test]
fn rejects_a_hard_bound_violation_without_selected_rows() {
    assert_eq!(
        problem().validate_warm_start(&primal(1.0, 0.0), &[], 1.0, 1e-9),
        Err(WarmStartError::Infeasible { row: 0 })
    );
}

#[test]
fn rejects_invalid_active_row_selections() {
    use WarmStartError as Error;

    let qp = problem();
    let origin = primal(0.0, 0.0);
    for (rows, expected) in [
        (&[0, 1, 2][..], Error::TooManyActiveRows),
        (&[0, 0][..], Error::DuplicateRow { row: 0 }),
        (&[3][..], Error::RowOutOfRange { row: 3 }),
        (&[usize::MAX][..], Error::RowOutOfRange { row: usize::MAX }),
        (&[0, 2][..], Error::DependentRow { row: 2 }),
    ] {
        assert_eq!(
            qp.validate_warm_start(&origin, rows, 0.0, 1e-9),
            Err(expected)
        );
    }
}

#[test]
fn rejects_zero_rows_and_applies_the_rank_tolerance() {
    let mut qp = problem();
    let origin = primal(0.0, 0.0);
    qp.a.data[1] = [0.0, 0.0];
    assert_eq!(
        qp.validate_warm_start(&origin, &[1], 0.0, 1e-9),
        Err(WarmStartError::ZeroRow { row: 1 })
    );

    qp.a.data[1] = [1.0, 1e-8];
    assert_eq!(
        qp.validate_warm_start(&origin, &[0, 1], 0.0, 1e-8),
        Err(WarmStartError::DependentRow { row: 1 })
    );
    assert_eq!(qp.validate_warm_start(&origin, &[0, 1], 0.0, 1e-9), Ok(()));
}

#[test]
fn applies_the_absolute_tightness_limit() {
    let qp = problem();
    let point = primal(-1.0, 0.0);
    assert_eq!(
        qp.validate_warm_start(&point, &[2], 1.0, 1e-9),
        Err(WarmStartError::NotTight { row: 2 })
    );
    assert_eq!(qp.validate_warm_start(&point, &[2], 2.0, 1e-9), Ok(()));
}

#[test]
fn rejects_invalid_tolerances_even_for_an_empty_selection() {
    let qp = problem();
    let origin = primal(0.0, 0.0);
    for (tightness, rank) in [
        (f64::NAN, 1e-9),
        (f64::INFINITY, 1e-9),
        (-1.0, 1e-9),
        (0.0, f64::NAN),
        (0.0, f64::INFINITY),
        (0.0, -1.0),
        (0.0, 0.0),
        (0.0, 1.0),
    ] {
        assert_eq!(
            qp.validate_warm_start(&origin, &[], tightness, rank),
            Err(WarmStartError::InvalidTolerance)
        );
    }
}

#[test]
fn rejects_non_finite_inputs_and_arithmetic() {
    use aegis_linalg::AegisError;

    let mut qp = problem();
    assert_eq!(
        qp.validate_warm_start(&primal(f64::NAN, 0.0), &[], 0.0, 1e-9),
        Err(WarmStartError::NonFinitePrimal)
    );
    assert_eq!(
        qp.validate_warm_start(&primal(0.0, -f64::MAX), &[], 0.0, 1e-9),
        Err(WarmStartError::NonFiniteArithmetic { row: 1 })
    );

    qp.b.data[3][0] = f64::INFINITY;
    assert_eq!(
        qp.validate_warm_start(&primal(0.0, 0.0), &[], 0.0, 1e-9),
        Err(WarmStartError::InvalidProblem(AegisError::NonFiniteInput))
    );
}
