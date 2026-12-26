use aegis_cbf::slack::{LyapunovRow, QpCoefficients, SlackError};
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

    // Certify the candidate with the KKT conditions.
    let dual1 = qp.h.data[1][1] * z[1];
    let dual2 = qp.h.data[2][2] * z[2];
    let upper = -(qp.h.data[0][0] * u + qp.a.data[1][0] * dual1 + qp.a.data[2][0] * dual2);
    let dual = [if u < limit { 0.0 } else { upper }, dual1, dual2, 0.0, 0.0];
    for ((row, [bound]), multiplier) in qp.a.data.into_iter().zip(qp.b.data).zip(dual) {
        let residual: f64 = row.iter().zip(z).map(|(a, z)| a * z).sum::<f64>() - bound;
        assert!(residual <= 1e-12 && multiplier >= 0.0);
        assert!((residual * multiplier).abs() <= 1e-12);
    }
    for (column, row) in qp.h.data.iter().enumerate() {
        let objective: f64 = row.iter().zip(z).map(|(h, z)| h * z).sum();
        let constraints: f64 = qp.a.data.iter().zip(dual).map(|(a, d)| a[column] * d).sum();
        assert!((objective + qp.c.data[column][0] + constraints).abs() <= 1e-12);
    }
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

#[test]
fn hard_limit_is_not_relaxed() {
    assert_close(solve(0.5), [0.5, 1.5, 0.5]);
}

const HARD: QpCoefficients<1, 2> = QpCoefficients {
    h: Mat { data: [[1.0]] },
    c: Mat { data: [[0.0]] },
    a: Mat {
        data: [[1.0], [f64::NAN]],
    },
    b: Mat {
        data: [[2.0], [f64::INFINITY]],
    },
    active_rows: 1,
};

const GOAL: LyapunovRow<1> = LyapunovRow {
    a: Mat { data: [[-1.0]] },
    b: -1.0,
};

fn error(hard: QpCoefficients<1, 2>, goal: LyapunovRow<1>, weight: f64) -> Option<SlackError> {
    hard.with_soft_rows::<2, 3, 5>([GOAL, goal], [1.0, weight])
        .err()
}

#[test]
fn rejects_invalid_weights_and_penalty_overflow() {
    for weight in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(error(HARD, GOAL, weight), Some(SlackError::InvalidWeight));
    }
    let overflow = Some(SlackError::PenaltyOverflow);
    assert_eq!(error(HARD, GOAL, f64::MAX), overflow);
    assert_eq!(error(HARD, GOAL, f64::MAX / 2.0), None);
}

#[test]
fn rejects_nonfinite_input_and_excess_active_rows() {
    let nonfinite = Some(SlackError::NonFiniteInput);
    let goal = LyapunovRow {
        b: f64::NAN,
        ..GOAL
    };
    assert_eq!(error(HARD, goal, 1.0), nonfinite);
    let a = Mat {
        data: [[f64::INFINITY]],
    };
    assert_eq!(error(HARD, LyapunovRow { a, ..GOAL }, 1.0), nonfinite);
    let mut hard = HARD;
    hard.active_rows = 2;
    assert_eq!(error(hard, GOAL, 1.0), Some(SlackError::InvalidDimensions));
    for field in 0..4 {
        let mut hard = HARD;
        let data = [
            &mut hard.h.data[0],
            &mut hard.c.data[0],
            &mut hard.a.data[0],
            &mut hard.b.data[0],
        ];
        data.into_iter().nth(field).unwrap()[0] = f64::NAN;
        assert_eq!(error(hard, GOAL, 1.0), nonfinite);
    }
}

#[test]
fn keeps_hard_rows_unrelaxed_and_penalties_separate() {
    let mut hard = HARD;
    hard.a.data[1] = [-1.0];
    hard.b.data[1] = [3.0];
    hard.active_rows = 2;
    let qp = hard
        .with_soft_rows::<2, 3, 7>([GOAL, GOAL], [1.0, 10.0])
        .unwrap();
    assert_eq!(
        qp.h.data,
        [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 20.0]]
    );
    assert_eq!(qp.c.data, [[0.0]; 3]);
    let a = [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [-1.0, -1.0, 0.0],
        [-1.0, 0.0, -1.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, -1.0],
        [0.0; 3],
    ];
    assert_eq!(qp.a.data, a);
    let b = [2.0, 3.0, -1.0, -1.0, 0.0, 0.0, 0.0];
    assert_eq!(qp.b.data, b.map(|bound| [bound]));
    assert_eq!(qp.active_rows, 6);
}

#[test]
fn rejects_insufficient_variables_and_rows() {
    let goals = [GOAL, GOAL];
    let expected = Some(SlackError::InvalidDimensions);
    let narrow = HARD.with_soft_rows::<2, 2, 5>(goals, [1.0; 2]);
    assert_eq!(narrow.err(), expected);
    let wide = HARD.with_soft_rows::<2, 4, 5>(goals, [1.0; 2]);
    assert_eq!(wide.err(), expected);
    let short = HARD.with_soft_rows::<2, 3, 4>(goals, [1.0; 2]);
    assert_eq!(short.err(), expected);
}

#[test]
fn builders_copy_nonzero_linear_objective() {
    let hard = QpCoefficients::<2, 1> {
        h: Mat {
            data: [[2.0, 0.5], [0.5, 3.0]],
        },
        c: Mat {
            data: [[-4.0], [5.0]],
        },
        a: Mat { data: [[1.0, 2.0]] },
        b: Mat { data: [[7.0]] },
        active_rows: 1,
    };
    let row = |a, b| LyapunovRow {
        a: Mat { data: [a] },
        b,
    };
    let rows = [row([3.0, 4.0], 8.0), row([5.0, 6.0], 9.0)];

    let qp = hard.with_soft_rows::<2, 4, 5>(rows, [1.0, 10.0]).unwrap();
    assert_eq!(qp.c.data, [[-4.0], [5.0], [0.0], [0.0]]);
    let h = [
        [2.0, 0.5, 0.0, 0.0],
        [0.5, 3.0, 0.0, 0.0],
        [0.0, 0.0, 2.0, 0.0],
        [0.0, 0.0, 0.0, 20.0],
    ];
    assert_eq!(qp.h.data, h);
    let a = [
        [1.0, 2.0, 0.0, 0.0],
        [3.0, 4.0, -1.0, 0.0],
        [5.0, 6.0, 0.0, -1.0],
        [0.0, 0.0, -1.0, 0.0],
        [0.0, 0.0, 0.0, -1.0],
    ];
    assert_eq!(qp.a.data, a);
    assert_eq!(qp.b.data, [[7.0], [8.0], [9.0], [0.0], [0.0]]);

    let qp = hard.with_lyapunov_slack::<3, 3>(rows[0], 1.0).unwrap();
    assert_eq!(qp.c.data, [[-4.0], [5.0], [0.0]]);
    let h = [[2.0, 0.5, 0.0], [0.5, 3.0, 0.0], [0.0, 0.0, 2.0]];
    assert_eq!(qp.h.data, h);
    let a = [[1.0, 2.0, 0.0], [3.0, 4.0, -1.0], [0.0, 0.0, -1.0]];
    assert_eq!(qp.a.data, a);
    assert_eq!(qp.b.data, [[7.0], [8.0], [0.0]]);
}
