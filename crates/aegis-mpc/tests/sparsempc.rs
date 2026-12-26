use aegis_linalg::Mat;
use aegis_mpc::{
    predict_states, LinearModel, PredictionError, PredictionMap, SparseError, SparseHorizon,
    TrackingTerm,
};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn model(offset: f64) -> LinearModel<1, 1> {
    LinearModel {
        a: scalar(2.0),
        b: scalar(1.0),
        offset: scalar(offset),
    }
}

#[test]
fn initial_state_and_offset_restrict_the_first_stage() {
    let sparse = SparseHorizon::<1, 1, 3>::new(&scalar(1.0), &[model(0.5); 2]).unwrap();
    let [first, second] = sparse.stages() else {
        panic!("expected two stages");
    };
    assert_eq!((first.a, first.offset), (scalar(0.0), scalar(2.5)));
    assert_eq!((second.a, second.offset), (scalar(2.0), scalar(0.5)));
}

#[test]
fn explicit_rollout_satisfies_every_stage_equality() {
    let models = [model(0.0); 2];
    let controls = [scalar(1.0), scalar(-1.0)];
    let states: [Mat<1, 1>; 2] = predict_states(&scalar(1.0), &models, &controls).unwrap();
    assert_eq!(states, [scalar(3.0), scalar(5.0)]);

    let sparse = SparseHorizon::<1, 1, 2>::new(&scalar(1.0), &models).unwrap();
    assert_eq!(sparse.stages()[0].offset, scalar(2.0));
    assert_eq!(
        sparse.residuals(&states, &controls).unwrap(),
        [scalar(0.0); 2]
    );
}

fn tracking(weight: f64, reference: f64) -> TrackingTerm<1> {
    TrackingTerm {
        weight: scalar(weight),
        reference: scalar(reference),
    }
}

#[test]
fn sparse_objective_matches_the_condensed_reference() {
    let (initial, models) = (scalar(1.0), [model(0.5); 2]);
    let controls = [scalar(1.0), scalar(-1.0)];
    let states: [Mat<1, 1>; 2] = predict_states(&initial, &models, &controls).unwrap();
    let (q, r, terminal) = (tracking(2.0, 1.0), tracking(4.0, -1.0), tracking(6.0, 2.0));

    let map = PredictionMap::<1, 1, 2, 2>::new(&initial, &models).unwrap();
    let cost = map.condense_cost(&[q; 2], &[r; 2], &terminal).unwrap();
    let u = Mat {
        data: [[1.0], [-1.0]],
    };
    let hu = cost.hessian.matmul(&u).unwrap();
    let expected = 0.5 * (hu.data[0][0] - hu.data[1][0]) + cost.linear.data[0][0]
        - cost.linear.data[1][0]
        + cost.constant;

    let sparse = SparseHorizon::<1, 1, 2>::new(&initial, &models).unwrap();
    let actual = sparse.objective(&states, &controls, &[q; 2], &[r; 2], &terminal);
    assert_eq!(actual, Ok(expected));
}

#[test]
fn minimizer_matches_the_condensed_reference() {
    let initial = scalar(1.0);
    let models = [model(0.5), model(-2.0)];
    let q = [tracking(2.0, 1.0), tracking(3.0, -2.0)];
    let r = [tracking(4.0, -1.0), tracking(5.0, 0.5)];
    let terminal = tracking(6.0, 2.0);

    let map = PredictionMap::<1, 1, 2, 2>::new(&initial, &models).unwrap();
    let cost = map.condense_cost(&q, &r, &terminal).unwrap();
    let [[h00, h01], [h10, h11]] = cost.hessian.data;
    let [[g0], [g1]] = cost.linear.data;
    let det = h00 * h11 - h01 * h10;
    let expected = [(h01 * g1 - h11 * g0) / det, (h10 * g0 - h00 * g1) / det];

    let sparse = SparseHorizon::<1, 1, 2>::new(&initial, &models).unwrap();
    let solution = sparse.minimize(&q, &r, &terminal).unwrap();
    for (control, expected) in solution.controls.iter().zip(expected) {
        assert!((control.data[0][0] - expected).abs() < 1e-12);
    }
    let [u0, u1] = expected;
    let condensed = 0.5 * (u0 * (h00 * u0 + h01 * u1) + u1 * (h10 * u0 + h11 * u1))
        + g0 * u0
        + g1 * u1
        + cost.constant;
    let actual = sparse
        .objective(&solution.states, &solution.controls, &q, &r, &terminal)
        .unwrap();
    assert!((actual - condensed).abs() < 1e-12);
}

#[test]
fn invalid_inputs_fail_explicitly() {
    let models = [model(0.0); 2];
    assert_eq!(
        SparseHorizon::<1, 1, 1>::new(&scalar(1.0), &models),
        Err(PredictionError::CapacityExceeded)
    );
    assert_eq!(
        SparseHorizon::<1, 1, 1>::new(&scalar(1.0), &[]),
        Err(PredictionError::EmptyHorizon)
    );
    let sparse = SparseHorizon::<1, 1, 2>::new(&scalar(1.0), &models).unwrap();
    let term = tracking(1.0, 0.0);
    assert_eq!(
        sparse.minimize(&[term], &[term; 2], &term),
        Err(SparseError::StageCountMismatch)
    );
    assert!(matches!(
        sparse.minimize(&[term; 2], &[tracking(-9.0, 0.0); 2], &term),
        Err(SparseError::Numerical(_))
    ));
}

#[test]
fn coupled_minimizer_is_stationary_under_rollout() {
    let model = LinearModel {
        a: Mat {
            data: [[1.0, 0.5], [-0.25, 1.0]],
        },
        b: Mat {
            data: [[1.0, 0.0], [0.5, 2.0]],
        },
        offset: Mat {
            data: [[0.3], [-0.2]],
        },
    };
    let initial = Mat {
        data: [[1.0], [-2.0]],
    };
    let term = TrackingTerm {
        weight: Mat {
            data: [[2.0, 0.5], [0.5, 1.0]],
        },
        reference: Mat {
            data: [[1.0], [-1.0]],
        },
    };
    let (models, terms) = ([model; 3], [term; 3]);
    let sparse = SparseHorizon::<2, 2, 3>::new(&initial, &models).unwrap();
    let solution = sparse.minimize(&terms, &terms, &term).unwrap();
    let cost = |controls: &[Mat<2, 1>; 3]| {
        let states: [Mat<2, 1>; 3] = predict_states(&initial, &models, controls).unwrap();
        sparse
            .objective(&states, controls, &terms, &terms, &term)
            .unwrap()
    };
    // Central differences are exact for a quadratic objective up to roundoff.
    for step in 0..3 {
        for axis in 0..2 {
            let (mut up, mut down) = (solution.controls, solution.controls);
            up[step].data[axis][0] += 1e-3;
            down[step].data[axis][0] -= 1e-3;
            assert!(((cost(&up) - cost(&down)) / 2e-3).abs() < 1e-8);
        }
    }
}
