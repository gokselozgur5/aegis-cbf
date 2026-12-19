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
