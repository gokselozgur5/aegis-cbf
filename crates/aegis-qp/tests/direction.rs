use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

const PRIMAL: ColVec<3> = Mat {
    data: [[1.0], [0.0], [0.0]],
};

fn problem() -> QpProblem<3, 3> {
    QpProblem {
        h: Mat {
            data: [[4.0, 1.0, 0.0], [1.0, 3.0, 0.0], [0.0, 0.0, 2.0]],
        },
        c: Mat {
            data: [[-3.0], [1.0], [-4.0]],
        },
        a: Mat {
            data: [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 1.0, 0.0]],
        },
        b: Mat {
            data: [[0.0], [10.0], [1.0]],
        },
        active_rows: 3,
    }
}

fn assert_vector(actual: ColVec<3>, expected: [f64; 3]) {
    for ([value], reference) in actual.data.into_iter().zip(expected) {
        assert!((value - reference).abs() < 1e-12, "{value} vs {reference}");
    }
}

#[test]
fn one_active_plane_matches_kkt_solution() {
    // Substituting y = -x into stationarity gives 5x = 1 and 2z = 4.
    let qp = problem();
    let result = qp.search_direction(&PRIMAL, &[2], 0.0, 1e-12).unwrap();
    assert_vector(result.step, [0.2, -0.2, 2.0]);
    assert_vector(result.multipliers, [0.0, 0.0, -1.6]);
}

#[test]
fn two_active_planes_match_kkt_solution() {
    // Substituting (x, -x, x) into stationarity gives 7x = 5.
    let qp = problem();
    let result = qp.search_direction(&PRIMAL, &[2, 0], 0.0, 1e-12).unwrap();
    let x = 5.0 / 7.0;
    assert_vector(result.step, [x, -x, x]);
    assert_vector(result.multipliers, [4.0 - 2.0 * x, 0.0, -1.0 - 3.0 * x]);
}
