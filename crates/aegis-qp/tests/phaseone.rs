use aegis_linalg::{AegisError, Mat};
use aegis_qp::QpProblem;

fn problem<const M: usize>(a: [[f64; 2]; M], b: [f64; M]) -> QpProblem<2, M> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat { data: [[0.0]; 2] },
        a: Mat { data: a },
        b: Mat {
            data: b.map(|bound| [bound]),
        },
        active_rows: M,
    }
}

#[test]
fn leaves_a_diagonal_boundary_at_the_origin() {
    let qp = problem([[1.0, 1.0]], [0.0]);
    let [[x], [y]] = qp.feasible_start(1).unwrap().data;
    assert!(x + y < 0.0);
}
