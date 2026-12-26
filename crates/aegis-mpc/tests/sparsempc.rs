use aegis_linalg::Mat;
use aegis_mpc::{predict_states, LinearModel, PredictionMap, SparseHorizon, TrackingTerm};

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
