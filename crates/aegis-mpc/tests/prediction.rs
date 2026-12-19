use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{predict_states, LinearModel, PredictionError};

fn vector<const N: usize>(values: [f64; N]) -> ColVec<N> {
    Mat {
        data: values.map(|value| [value]),
    }
}

#[test]
fn time_varying_models_match_explicit_rollout_at_capacity() {
    let models = [
        LinearModel {
            a: Mat {
                data: [[1.0, 2.0], [0.0, 1.0]],
            },
            b: vector([0.0, 2.0]),
            offset: vector([1.0, 0.0]),
        },
        LinearModel {
            a: Mat {
                data: [[2.0, 0.0], [-1.0, 1.0]],
            },
            b: vector([1.0, -1.0]),
            offset: vector([0.0, 3.0]),
        },
    ];
    let (x, y) = (2.0, -1.0);
    let (u0, u1) = (3.0, -2.0);
    let first = [x + 2.0 * y + 1.0, y + 2.0 * u0];
    let second = [2.0 * first[0] + u1, -first[0] + first[1] - u1 + 3.0];

    let predicted: [ColVec<2>; 2] =
        predict_states(&vector([x, y]), &models, &[vector([u0]), vector([u1])]).unwrap();
    assert_eq!(predicted, [vector(first), vector(second)]);
}

#[test]
fn horizon_one_preserves_state_and_control_dimensions() {
    let model = LinearModel {
        a: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        b: vector([2.0, -1.0]),
        offset: vector([0.0, 0.0]),
    };
    let initial = vector([1.0, 2.0]);
    let control = vector([3.0]);

    let predicted: [ColVec<2>; 1] = predict_states(&initial, &[model], &[control]).unwrap();
    assert_eq!(predicted, [vector([7.0, -1.0])]);
    assert_eq!(
        predict_states::<2, 1, 2>(&initial, &[model], &[control]),
        Ok([vector([7.0, -1.0]), vector([0.0, 0.0])])
    );
    assert_eq!(
        predict_states::<2, 1, 1>(&initial, &[model; 2], &[control; 2]),
        Err(PredictionError::CapacityExceeded)
    );
    assert_eq!(
        predict_states::<2, 1, 1>(&initial, &[], &[]),
        Err(PredictionError::EmptyHorizon)
    );
    assert_eq!(
        predict_states::<2, 1, 1>(&initial, &[model], &[]),
        Err(PredictionError::ControlCountMismatch)
    );
    assert_eq!(
        predict_states::<2, 1, 1>(&initial, &[model], &[control; 2]),
        Err(PredictionError::ControlCountMismatch)
    );
}

#[test]
fn rejects_nonfinite_operands_and_overflow() {
    let model = LinearModel {
        a: vector([1.0]),
        b: vector([1.0]),
        offset: vector([0.0]),
    };
    let cases = [
        (model, f64::NAN, 0.0),
        (model, 0.0, f64::INFINITY),
        (
            LinearModel {
                offset: vector([f64::NEG_INFINITY]),
                ..model
            },
            0.0,
            0.0,
        ),
        (model, f64::MAX, f64::MAX),
    ];

    for (model, state, control) in cases {
        assert_eq!(
            predict_states::<1, 1, 1>(&vector([state]), &[model], &[vector([control])]),
            Err(PredictionError::NonFinite)
        );
    }
}

#[test]
fn rejects_zero_state_or_control_dimension() {
    let no_state = LinearModel {
        a: Mat { data: [] },
        b: Mat { data: [] },
        offset: vector([]),
    };
    let no_control = LinearModel {
        a: vector([1.0]),
        b: Mat { data: [[]] },
        offset: vector([0.0]),
    };
    assert_eq!(
        predict_states::<0, 1, 1>(&vector([]), &[no_state], &[vector([0.0])]),
        Err(PredictionError::ZeroDimension)
    );
    assert_eq!(
        predict_states::<1, 0, 1>(&vector([0.0]), &[no_control], &[vector([])]),
        Err(PredictionError::ZeroDimension)
    );
}
