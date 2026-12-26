use aegis_linalg::{AegisError, ColVec, Mat};
use aegis_qp::{ConstantRowError, QpProblem};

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
