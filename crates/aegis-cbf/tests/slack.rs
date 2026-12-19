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
