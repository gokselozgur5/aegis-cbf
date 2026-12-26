use aegis_linalg::{AegisError, ColVec, Mat};
use aegis_qp::{ActiveSetError, ConstantRowError, QpProblem};

fn problem(bounds: [f64; 3]) -> QpProblem<2, 3> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: ColVec {
            data: [[0.0], [0.0]],
        },
        a: Mat {
            data: [[0.0, 0.0], [1.0, 0.0], [-0.0, -0.0]],
        },
        b: Mat {
            data: bounds.map(|bound| [bound]),
        },
        active_rows: 3,
    }
}

#[test]
fn names_the_original_row_of_an_impossible_bound() {
    assert_eq!(
        problem([1.0, 2.0, -1.0]).classify_constant_rows(),
        Err(ConstantRowError::Infeasible { row: 2 })
    );
}

#[test]
fn drops_redundant_rows_and_retains_the_rest_in_order() {
    let mut qp = problem([1.0, 2.0, -1.0]);
    qp.active_rows = 2;
    let rows = qp.classify_constant_rows().unwrap();
    assert_eq!(rows.retained(), [1]);
    assert_eq!(rows.redundant(), [0]);
}

#[test]
fn treats_both_signed_zero_bounds_as_redundant() {
    let rows = problem([0.0, 2.0, -0.0]).classify_constant_rows().unwrap();
    assert_eq!(rows.retained(), [1]);
    assert_eq!(rows.redundant(), [0, 2]);
}

#[test]
fn rejects_invalid_input_before_classification() {
    let mut qp = problem([-1.0, 2.0, 1.0]);
    qp.active_rows = 4;
    assert_eq!(
        qp.classify_constant_rows(),
        Err(ConstantRowError::Input(
            AegisError::ActiveRowCapacityExceeded
        ))
    );
}

#[test]
fn solver_names_the_original_row_of_an_impossible_bound() {
    assert_eq!(
        problem([1.0, 2.0, -1.0]).solve_active_set(0, 8),
        Err(ActiveSetError::ConstantRowInfeasible { row: 2 })
    );
}

#[test]
fn solver_keeps_reporting_invalid_input_as_a_start_failure() {
    let mut qp = problem([-1.0, 2.0, 1.0]);
    qp.active_rows = 4;
    assert_eq!(
        qp.solve_active_set(0, 8),
        Err(ActiveSetError::FeasibleStart(
            AegisError::ActiveRowCapacityExceeded
        ))
    );
}
