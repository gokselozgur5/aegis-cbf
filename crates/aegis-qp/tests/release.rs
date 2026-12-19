use aegis_linalg::{ColVec, Mat};
use aegis_qp::{QpProblem, ReleaseError, WarmStartError};

const ORIGIN: ColVec<2> = Mat { data: [[0.0]; 2] };

fn problem() -> QpProblem<2, 2> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-2.0], [-1.0]],
        },
        a: Mat {
            data: [[-1.0, 0.0], [0.0, 1.0]],
        },
        b: ORIGIN,
        active_rows: 2,
    }
}

#[test]
fn releasing_spurious_lower_bound_lowers_objective() {
    // Minimize (x² + y²)/2 - 2x - y with x >= 0 and y <= 0.
    let qp = problem();
    let working_set = [1, 0];
    let at_origin = qp
        .search_direction(&ORIGIN, &working_set, 0.0, 1e-12)
        .unwrap();
    assert_eq!(at_origin.step, ORIGIN);
    assert_eq!(at_origin.multipliers.data, [[-2.0], [1.0]]);
    let dual = &at_origin.multipliers;
    let released = qp.select_release_row(&ORIGIN, &working_set, dual, 0.0, 1e-12, 1e-9);
    assert_eq!(released, Ok(Some(0)));

    let next = qp.search_direction(&ORIGIN, &[1], 0.0, 1e-12).unwrap();
    let [[x], [y]] = next.step.data;
    assert_eq!((x, y), (2.0, 0.0));
    assert_eq!(next.multipliers.data, [[0.0], [1.0]]);
    let objective = 0.5 * (x * x + y * y) - 2.0 * x - y;
    assert!(objective < 0.0);
    let kkt = qp.kkt_residuals(&next.step, &next.multipliers).unwrap();
    assert!(kkt.passes());
}

#[test]
fn ties_use_original_row_order_and_small_multipliers_stay_active() {
    let qp = problem();
    for (values, expected) in [
        ([-2.0, -2.0], Some(0)),
        ([-2.0, -2.125], Some(0)),
        ([-2.0, -2.25], Some(1)),
        ([-0.125, -0.25], Some(1)),
        ([0.0, -0.125], None),
    ] {
        let dual = Mat {
            data: values.map(|value| [value]),
        };
        for active in [[0, 1], [1, 0]] {
            assert_eq!(
                qp.select_release_row(&ORIGIN, &active, &dual, 0.0, 1e-12, 0.125),
                Ok(expected)
            );
        }
    }
    assert_eq!(
        qp.select_release_row(&ORIGIN, &[], &ORIGIN, 0.0, 1e-12, 0.0),
        Ok(None)
    );
}

#[test]
fn rejects_invalid_release_inputs() {
    let qp = problem();
    for (active, error) in [
        (&[2][..], WarmStartError::RowOutOfRange { row: 2 }),
        (&[0, 0][..], WarmStartError::DuplicateRow { row: 0 }),
        (&[0, 1, 0][..], WarmStartError::TooManyActiveRows),
    ] {
        assert_eq!(
            qp.select_release_row(&ORIGIN, active, &ORIGIN, 0.0, 1e-12, 0.0),
            Err(ReleaseError::InvalidWarmStart(error))
        );
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let dual = Mat {
            data: [[-1.0], [value]],
        };
        assert_eq!(
            qp.select_release_row(&ORIGIN, &[0, 1], &dual, 0.0, 1e-12, 0.0),
            Err(ReleaseError::NonFiniteMultiplier { row: 1 })
        );
    }
    for tolerance in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            qp.select_release_row(&ORIGIN, &[0], &ORIGIN, 0.0, 1e-12, tolerance),
            Err(ReleaseError::InvalidDualTolerance)
        );
    }
}
