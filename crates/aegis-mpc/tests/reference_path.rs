use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{reference_errors, LinearModel, PredictionError, ReferenceError};

fn scalar(value: f64) -> ColVec<1> {
    Mat { data: [[value]] }
}

fn model(offset: f64) -> LinearModel<1, 1> {
    LinearModel {
        a: scalar(1.0),
        b: scalar(1.0),
        offset: scalar(offset),
    }
}

#[test]
fn errors_match_direct_simulation_with_a_separate_terminal_reference() {
    let models = [model(0.5); 2];
    let controls = [scalar(1.0); 2];
    let references = [scalar(1.0), scalar(2.0)];
    let predicted =
        reference_errors::<1, 1, 3>(&scalar(0.0), &models, &controls, &references, &scalar(10.0))
            .unwrap();

    let mut state = 0.0;
    let mut expected = [scalar(0.0); 3];
    for step in 0..2 {
        state = state + 1.0 + 0.5;
        expected[step] = scalar(state - references[step].data[0][0]);
    }
    assert_eq!(expected, [scalar(0.5), scalar(1.0), scalar(0.0)]);
    assert_eq!(predicted.stages, expected);
    assert_eq!(predicted.terminal, scalar(state - 10.0));
    assert_eq!(predicted.terminal, scalar(-7.0));
}

#[test]
fn non_finite_references_and_errors_are_rejected() {
    let run = |initial: f64, reference: f64, terminal: f64| {
        reference_errors::<1, 1, 1>(
            &scalar(initial),
            &[model(0.0)],
            &[scalar(0.0)],
            &[scalar(reference)],
            &scalar(terminal),
        )
    };
    for bad in [f64::NAN, f64::INFINITY] {
        let rejected = Err(ReferenceError::NonFiniteReference);
        assert_eq!(run(0.0, bad, 0.0), rejected);
        assert_eq!(run(0.0, 0.0, bad), rejected);
    }
    let overflow = Err(ReferenceError::Prediction(PredictionError::NonFinite));
    assert_eq!(run(f64::MAX, -f64::MAX, 0.0), overflow);
    assert_eq!(run(f64::MAX, 0.0, -f64::MAX), overflow);
}

#[test]
fn horizon_and_reference_count_errors_are_explicit() {
    let run = |horizon: usize, count: usize| {
        reference_errors::<1, 1, 2>(
            &scalar(0.0),
            &[model(0.0); 3][..horizon],
            &[scalar(0.0); 3][..horizon],
            &[scalar(0.0); 3][..count],
            &scalar(0.0),
        )
    };
    let prediction = |error| Err(ReferenceError::Prediction(error));
    assert_eq!(run(0, 0), prediction(PredictionError::EmptyHorizon));
    assert_eq!(run(3, 3), prediction(PredictionError::CapacityExceeded));
    for count in [1, 3] {
        assert_eq!(run(2, count), Err(ReferenceError::ReferenceCountMismatch));
    }
}
