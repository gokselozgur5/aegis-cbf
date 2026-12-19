use aegis_cbf::slack::{LyapunovRow, QpCoefficients};
use aegis_linalg::Mat;

const HARD: QpCoefficients<1, 3> = QpCoefficients {
    h: Mat { data: [[2.0]] },
    c: Mat { data: [[0.0]] },
    a: Mat {
        data: [[1.0], [-1.0], [9.0]],
    },
    b: Mat {
        data: [[0.0], [2.0], [-9.0]],
    },
    active_rows: 2,
};

const TRACKING: LyapunovRow<1> = LyapunovRow {
    a: Mat { data: [[-1.0]] },
    b: -1.0,
};

#[test]
fn appends_only_the_tracking_slack_and_its_lower_bound() {
    let qp = HARD.with_lyapunov_slack::<2, 5>(TRACKING, 3.0).unwrap();
    assert_eq!(qp.h.data, [[2.0, 0.0], [0.0, 6.0]]);
    assert_eq!(qp.c.data, [[0.0], [0.0]]);
    assert_eq!(
        qp.a.data,
        [
            [1.0, 0.0],
            [-1.0, 0.0],
            [-1.0, -1.0],
            [0.0, -1.0],
            [0.0, 0.0]
        ]
    );
    assert_eq!(qp.b.data, [[0.0], [2.0], [-1.0], [0.0], [0.0]]);
    assert_eq!(qp.active_rows, 4);
}
