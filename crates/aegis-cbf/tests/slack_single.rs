use aegis_cbf::slack::{LyapunovRow, QpCoefficients};
use aegis_linalg::Mat;

const HARD: QpCoefficients<1, 3> = QpCoefficients {
    h: Mat { data: [[2.0]] },
    c: Mat { data: [[0.5]] },
    a: Mat {
        data: [[1.0], [-1.0], [9.0]],
    },
    b: Mat {
        data: [[0.0], [2.0], [-9.0]],
    },
    active_rows: 2,
};

#[track_caller]
fn assert_same<const R: usize>(bound: f64, weight: f64) {
    let row = LyapunovRow {
        a: Mat { data: [[-1.0]] },
        b: bound,
    };
    assert_eq!(
        HARD.with_lyapunov_slack::<2, R>(row, weight),
        HARD.with_soft_rows::<1, 2, R>([row], [weight])
    );
}

#[test]
fn single_slack_matches_one_soft_row() {
    assert_same::<5>(-1.0, 3.0);
    assert_same::<4>(-1.0, 0.0);
    assert_same::<4>(-1.0, f64::MAX);
    assert_same::<4>(f64::NAN, 3.0);
    assert_same::<3>(-1.0, 3.0);
    // Two faults in one call also fix the order of the errors.
    assert_same::<3>(-1.0, 0.0);
    assert_same::<3>(f64::NAN, 3.0);
}
