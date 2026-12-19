use aegis_linalg::Mat;
use aegis_mpc::{BoxBounds, LinearModel, PredictionMap, TrackingTerm};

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

fn tracking(weight: f64, reference: f64) -> TrackingTerm<1> {
    TrackingTerm {
        weight: scalar(weight),
        reference: scalar(reference),
    }
}

#[test]
fn reduced_cost_matches_direct_tracking() {
    let map = PredictionMap::<1, 1, 2, 2>::new(&scalar(1.0), &models()).unwrap();
    let cost = map
        .condense_cost(
            &[tracking(2.0, 1.0); 2],
            &[tracking(4.0, -1.0); 2],
            &tracking(6.0, 2.0),
        )
        .unwrap();
    for [u, v] in [
        [0.0, 0.0],
        [1.0, 0.0],
        [-1.0, 0.0],
        [0.0, 1.0],
        [0.0, -1.0],
        [2.0, -3.0],
    ] {
        let [x, y] = rollout([u, v]);
        let direct = (x - 1.0).powi(2)
            + (y - 1.0).powi(2)
            + 2.0 * ((u + 1.0).powi(2) + (v + 1.0).powi(2))
            + 3.0 * (y - 2.0).powi(2);
        let [[a, b], [c, d]] = cost.hessian.data;
        let [[e], [f]] = cost.linear.data;
        let reduced =
            0.5 * (u * (a * u + b * v) + v * (c * u + d * v)) + e * u + f * v + cost.constant;
        assert_eq!(b, c);
        assert!((reduced - direct).abs() < 1e-10);
    }
}

fn limits(lower: f64, upper: f64) -> BoxBounds<1> {
    BoxBounds {
        lower: scalar(lower),
        upper: scalar(upper),
    }
}

#[test]
fn reduced_bounds_match_direct_residuals() {
    let map = PredictionMap::<1, 1, 2, 2>::new(&scalar(1.0), &models()).unwrap();
    let state_bounds = [limits(1.0, 4.0), limits(-2.0, 1.0)];
    let input_bounds = [limits(-1.0, 2.0), limits(-3.0, 1.0)];
    let bounds = map
        .condense_bounds::<9>(&state_bounds, &input_bounds)
        .unwrap();
    assert_eq!(bounds.active_rows, 8);
    assert_eq!(bounds.a.data[8], [0.0; 2]);
    assert_eq!(bounds.b.data[8], [0.0]);
    for (controls, feasible) in [
        ([0.0, 0.0], true),
        ([2.0, -3.0], false),
        ([-2.0, 2.0], false),
    ] {
        let [u, v] = controls;
        let [x, y] = rollout(controls);
        let direct = [
            x - 4.0,
            1.0 - x,
            u - 2.0,
            -1.0 - u,
            y - 1.0,
            -2.0 - y,
            v - 1.0,
            -3.0 - v,
        ];
        let mut reduced = [0.0; 8];
        for (i, residual) in reduced.iter_mut().enumerate() {
            let [a, b] = bounds.a.data[i];
            *residual = a * u + b * v - bounds.b.data[i][0];
        }
        assert_eq!(reduced, direct);
        assert_eq!(reduced.iter().all(|&value| value <= 0.0), feasible);
    }
}
