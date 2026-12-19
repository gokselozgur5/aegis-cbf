use aegis_linalg::{AegisError, Mat};
use aegis_mpc::{finite_horizon_lqr, LqrError, LqrStage};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

#[test]
fn preserves_control_cost_when_terminal_weight_dominates() {
    let stage = LqrStage {
        a: scalar(1.0),
        b: scalar(1.0),
        q: scalar(0.0),
        r: scalar(1.0),
    };
    let solution = finite_horizon_lqr::<1, 1, 1>(&[stage], &scalar(1e20)).unwrap();
    assert_eq!(solution.gains, [scalar(-1.0)]);
    assert_eq!(solution.values, [scalar(1.0)]);
}

fn assert_close<const R: usize, const C: usize>(actual: Mat<R, C>, expected: [[f64; C]; R]) {
    for (row, reference) in actual.data.iter().zip(expected) {
        for (&value, target) in row.iter().zip(reference) {
            assert!((value - target).abs() < 1e-12, "{value} != {target}");
        }
    }
}

#[test]
fn matches_two_step_scalar_recurrence_with_terminal_cost() {
    let stages = [
        LqrStage {
            a: scalar(1.0),
            b: scalar(2.0),
            q: scalar(3.0),
            r: scalar(5.0),
        },
        LqrStage {
            a: scalar(2.0),
            b: scalar(1.0),
            q: scalar(1.0),
            r: scalar(2.0),
        },
    ];
    let output = finite_horizon_lqr::<1, 1, 3>(&stages, &scalar(2.0)).unwrap();

    // P2 = 2 gives K1 = -4/4 and P1 = 1 + 2 + 2 = 5.
    // P1 = 5 gives K0 = -10/25 and P0 = 3 + 0.2 + 0.8 = 4.
    assert_close(output.gains[1], [[-1.0]]);
    assert_close(output.values[1], [[5.0]]);
    assert_close(output.gains[0], [[-0.4]]);
    assert_close(output.values[0], [[4.0]]);
    assert_eq!(output.gains[2], scalar(0.0));
    assert_eq!(output.values[2], scalar(0.0));
}

#[test]
fn matches_coupled_matrix_recurrence() {
    let dynamics = Mat {
        data: [[1.0, 1.0], [0.0, 1.0]],
    };
    let stage = LqrStage {
        a: dynamics,
        b: dynamics,
        q: Mat {
            data: [[1.0, 0.0], [0.0, 2.0]],
        },
        r: Mat {
            data: [[2.0, 1.0], [1.0, 3.0]],
        },
    };
    let terminal = Mat {
        data: [[2.0, 1.0], [1.0, 2.0]],
    };
    let output = finite_horizon_lqr::<2, 2, 1>(&[stage], &terminal).unwrap();

    // The control block is [[4, 4], [4, 9]], and B^T P A is [[2, 3], [3, 6]].
    assert_close(output.gains[0], [[-0.3, -0.15], [-0.2, -0.6]]);
    assert_close(output.values[0], [[1.8, 0.9], [0.9, 3.95]]);
    assert_eq!(output.values[0].data[0][1], output.values[0].data[1][0]);
}

fn uncontrolled_stage() -> LqrStage<1, 1> {
    LqrStage {
        a: scalar(1.0),
        b: scalar(0.0),
        q: scalar(1.0),
        r: scalar(0.0),
    }
}

#[test]
fn rejects_a_singular_control_block() {
    assert_eq!(
        finite_horizon_lqr::<1, 1, 1>(&[uncontrolled_stage()], &scalar(1.0)),
        Err(LqrError::Numerical(AegisError::NotPositiveDefinite))
    );
}

#[test]
fn rejects_invalid_dimensions_and_horizons() {
    assert_eq!(
        finite_horizon_lqr::<1, 1, 1>(&[], &scalar(1.0)),
        Err(LqrError::EmptyHorizon)
    );
    assert_eq!(
        finite_horizon_lqr::<1, 1, 0>(&[uncontrolled_stage()], &scalar(1.0)),
        Err(LqrError::CapacityExceeded)
    );
    let no_state = LqrStage {
        a: Mat { data: [] },
        b: Mat { data: [] },
        q: Mat { data: [] },
        r: scalar(1.0),
    };
    assert_eq!(
        finite_horizon_lqr::<0, 1, 1>(&[no_state], &Mat { data: [] }),
        Err(LqrError::ZeroDimension)
    );
}

#[test]
fn rejects_nonfinite_weights_and_dynamics() {
    let mut stage = uncontrolled_stage();
    assert_eq!(
        finite_horizon_lqr::<1, 1, 1>(&[stage], &scalar(f64::NAN)),
        Err(LqrError::NonFiniteWeight)
    );
    stage.a = scalar(f64::INFINITY);
    assert_eq!(
        finite_horizon_lqr::<1, 1, 1>(&[stage], &scalar(1.0)),
        Err(LqrError::Numerical(AegisError::NonFiniteInput))
    );
}

#[test]
fn rejects_asymmetric_weights() {
    let stage = LqrStage {
        a: Mat {
            data: [[0.0; 2]; 2],
        },
        b: Mat { data: [[0.0]; 2] },
        q: Mat {
            data: [[1.0, 0.0], [1.0, 1.0]],
        },
        r: scalar(1.0),
    };
    assert_eq!(
        finite_horizon_lqr::<2, 1, 1>(
            &[stage],
            &Mat {
                data: [[0.0; 2]; 2]
            }
        ),
        Err(LqrError::AsymmetricWeight)
    );
}

#[test]
fn rejects_overflow_from_finite_inputs() {
    let mut stage = uncontrolled_stage();
    stage.a = scalar(f64::MAX);
    stage.r = scalar(1.0);
    assert_eq!(
        finite_horizon_lqr::<1, 1, 1>(&[stage], &scalar(2.0)),
        Err(LqrError::Numerical(AegisError::NonFiniteInput))
    );
}
