use aegis_linalg::Mat;
use aegis_mpc::{LinearModel, PredictionMap};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn models() -> [LinearModel<1, 1>; 2] {
    [
        LinearModel {
            a: scalar(2.0),
            b: scalar(1.0),
            offset: scalar(1.0),
        },
        LinearModel {
            a: scalar(-1.0),
            b: scalar(2.0),
            offset: scalar(2.0),
        },
    ]
}

fn rollout([u, v]: [f64; 2]) -> [f64; 2] {
    let x = 3.0 + u;
    [x, -x + 2.0 * v + 2.0]
}

#[test]
fn affine_predictions_match_direct_rollout_with_padding() {
    let map = PredictionMap::<1, 1, 3, 3>::new(&scalar(1.0), &models()).unwrap();
    assert_eq!(map.control_count(), 2);
    let candidate = Mat {
        data: [[2.0], [-3.0], [99.0]],
    };
    let expected = rollout([2.0, -3.0]);
    assert_eq!(map.states().len(), expected.len());
    for (state, expected) in map.states().iter().zip(expected) {
        let linear = state.gain.matmul(&candidate).unwrap().data[0][0];
        assert_eq!(linear + state.offset.data[0][0], expected);
    }
}
