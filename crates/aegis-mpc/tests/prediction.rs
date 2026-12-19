use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{predict_states, LinearModel};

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
