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

#[test]
fn solves_conflicting_tracking_and_hard_bound() {
    let qp = HARD.with_lyapunov_slack::<2, 4>(TRACKING, 3.0).unwrap();
    // Solve the candidate active set consisting of the upper control bound
    // and the tracking inequality, then certify optimality with the KKT conditions.
    let [upper, _, tracking, _] = qp.a.data;
    let [[upper_bound], _, [tracking_bound], _] = qp.b.data;
    let u = upper_bound / upper[0];
    let slack = (tracking_bound - tracking[0] * u) / tracking[1];
    let z = [u, slack];
    let gradient = qp.h.data.map(|row| row[0] * u + row[1] * slack);
    let tracking_dual = -(gradient[1] + qp.c.data[1][0]) / tracking[1];
    let upper_dual = -(gradient[0] + qp.c.data[0][0] + tracking[0] * tracking_dual) / upper[0];

    let dual = [upper_dual, 0.0, tracking_dual, 0.0];
    for ((row, [bound]), multiplier) in qp.a.data.into_iter().zip(qp.b.data).zip(dual) {
        let residual = row[0] * u + row[1] * slack - bound;
        assert!(residual <= 0.0);
        assert!(multiplier >= 0.0);
        assert_eq!(residual * multiplier, 0.0);
    }
    for (column, (quadratic, [linear])) in gradient.into_iter().zip(qp.c.data).enumerate() {
        let constraint_gradient: f64 =
            qp.a.data
                .iter()
                .zip(dual)
                .map(|(row, multiplier)| row[column] * multiplier)
                .sum();
        assert_eq!(quadratic + linear + constraint_gradient, 0.0);
    }
    assert_eq!(z, [0.0, 1.0]);
    assert!(tracking[0] * u > tracking_bound);
}

#[test]
fn rejects_invalid_weights_and_penalty_overflow() {
    use aegis_cbf::slack::SlackError;

    for weight in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            HARD.with_lyapunov_slack::<2, 4>(TRACKING, weight),
            Err(SlackError::InvalidWeight)
        );
    }
    assert_eq!(
        HARD.with_lyapunov_slack::<2, 4>(TRACKING, f64::MAX),
        Err(SlackError::PenaltyOverflow)
    );
    let qp = HARD
        .with_lyapunov_slack::<2, 4>(TRACKING, f64::MAX / 2.0)
        .unwrap();
    assert_eq!(qp.h.data[1][1], f64::MAX);
}

#[test]
fn rejects_invalid_variable_count_and_row_capacity() {
    use aegis_cbf::slack::SlackError;

    assert_eq!(
        HARD.with_lyapunov_slack::<1, 4>(TRACKING, 1.0),
        Err(SlackError::InvalidDimensions)
    );
    assert_eq!(
        HARD.with_lyapunov_slack::<3, 4>(TRACKING, 1.0),
        Err(SlackError::InvalidDimensions)
    );
    assert_eq!(
        HARD.with_lyapunov_slack::<2, 3>(TRACKING, 1.0),
        Err(SlackError::InvalidDimensions)
    );
    for active_rows in [4, usize::MAX] {
        let hard = QpCoefficients {
            active_rows,
            ..HARD
        };
        assert_eq!(
            hard.with_lyapunov_slack::<2, 6>(TRACKING, 1.0),
            Err(SlackError::InvalidDimensions)
        );
        assert_eq!(hard.active_rows, active_rows);
    }
}

#[test]
fn rejects_nonfinite_active_data_and_ignores_unused_rows() {
    use aegis_cbf::slack::SlackError;

    let mut hard = HARD;
    hard.a.data[2][0] = f64::NAN;
    hard.b.data[2][0] = f64::INFINITY;
    let qp = hard.with_lyapunov_slack::<2, 5>(TRACKING, 3.0).unwrap();
    assert_eq!(qp.a.data[4], [0.0, 0.0]);
    assert_eq!(qp.b.data[4], [0.0]);

    let tracking = LyapunovRow {
        b: f64::NEG_INFINITY,
        ..TRACKING
    };
    assert_eq!(
        hard.with_lyapunov_slack::<2, 4>(tracking, 3.0),
        Err(SlackError::NonFiniteInput)
    );
    hard.active_rows = 3;
    assert_eq!(
        hard.with_lyapunov_slack::<2, 5>(TRACKING, 3.0),
        Err(SlackError::NonFiniteInput)
    );
}
