use aegis_cbf::slack::{LyapunovRow, QpCoefficients};
use aegis_linalg::Mat;

// Goals `u <= -1` and `-u <= -1` conflict; the hard limit is `u <= limit`.
fn solve(limit: f64) -> [f64; 3] {
    let hard = QpCoefficients::<1, 1> {
        h: Mat { data: [[1.0]] },
        c: Mat { data: [[0.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[limit]] },
        active_rows: 1,
    };
    let rows = [1.0, -1.0].map(|a| LyapunovRow {
        a: Mat { data: [[a]] },
        b: -1.0,
    });
    let qp = hard.with_soft_rows::<2, 3, 5>(rows, [1.0, 10.0]).unwrap();

    // Candidate active set: both goals, plus the hard limit if it is crossed.
    let (mut curvature, mut linear) = (qp.h.data[0][0], qp.c.data[0][0]);
    for i in 0..2 {
        let (a, b, penalty) = (
            qp.a.data[1 + i][0],
            qp.b.data[1 + i][0],
            qp.h.data[1 + i][1 + i],
        );
        curvature += penalty * a * a;
        linear -= penalty * a * b;
    }
    let u = (-linear / curvature).min(qp.b.data[0][0]);
    let z = [0, 1, 2].map(|i| match i {
        0 => u,
        _ => qp.a.data[i][0] * u - qp.b.data[i][0],
    });

    z
}

#[track_caller]
fn assert_close(actual: [f64; 3], expected: [f64; 3]) {
    for (actual, expected) in actual.into_iter().zip(expected) {
        assert!((actual - expected).abs() <= 1e-6, "{actual} != {expected}");
    }
}

#[test]
fn cheaper_slack_absorbs_more_deviation() {
    assert_close(solve(2.0), [18.0 / 23.0, 41.0 / 23.0, 5.0 / 23.0]);
}
