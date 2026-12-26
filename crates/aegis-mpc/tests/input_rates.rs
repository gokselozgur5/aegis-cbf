use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{CondenseError, CondensedCost, PredictionError, TrackingTerm};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn rate(weight: f64) -> TrackingTerm<1> {
    TrackingTerm {
        weight: scalar(weight),
        reference: scalar(0.0),
    }
}

fn evaluate<const N: usize>(cost: &CondensedCost<N>, controls: [f64; N]) -> f64 {
    let mut total = cost.constant;
    for ((row, &[linear]), u) in cost
        .hessian
        .data
        .iter()
        .zip(&cost.linear.data)
        .zip(controls)
    {
        let product: f64 = row.iter().zip(controls).map(|(h, v)| h * v).sum();
        total += u * (0.5 * product + linear);
    }
    total
}

#[test]
fn objective_matches_the_stage_by_stage_sum() {
    let cost = rate(1.0).condense_rates::<3>(&scalar(2.0), 3).unwrap();
    let direct = 0.5 * (1.0 + 0.0 + 4.0);
    assert_eq!(evaluate(&cost, [3.0, 3.0, 5.0]), direct);
}

#[test]
fn horizon_one_penalizes_the_change_from_the_previous_control() {
    let previous: ColVec<1> = scalar(2.0);
    let cost = rate(1.0).condense_rates::<1>(&previous, 1).unwrap();
    assert_eq!(evaluate(&cost, [3.0]), 0.5);
}

#[test]
fn vector_inputs_couple_adjacent_stages_and_leave_padding_zero() {
    let term = TrackingTerm {
        weight: Mat {
            data: [[2.0, 1.0], [1.0, 4.0]],
        },
        reference: Mat {
            data: [[1.0], [-1.0]],
        },
    };
    let previous = Mat {
        data: [[1.0], [2.0]],
    };
    let cost = term.condense_rates::<5>(&previous, 2).unwrap();
    // Increments are [1, -1] and [2, 1]; errors are [0, 0] and [1, 2].
    assert_eq!(evaluate(&cost, [2.0, 1.0, 4.0, 2.0, 99.0]), 11.0);
}

#[test]
fn invalid_horizons_return_typed_errors() {
    let previous = scalar(0.0);
    assert_eq!(
        rate(1.0).condense_rates::<2>(&previous, 0),
        Err(CondenseError::Prediction(PredictionError::EmptyHorizon))
    );
    for horizon in [3, usize::MAX] {
        assert_eq!(
            rate(1.0).condense_rates::<2>(&previous, horizon),
            Err(CondenseError::CapacityExceeded)
        );
    }
}

#[test]
fn nonfinite_and_nonsymmetric_inputs_are_rejected() {
    let mut bad_reference = rate(1.0);
    bad_reference.reference = scalar(f64::INFINITY);
    for (term, previous) in [
        (rate(f64::NAN), 0.0),
        (rate(1.0), f64::NAN),
        (rate(0.0), f64::INFINITY),
        (bad_reference, 0.0),
    ] {
        assert_eq!(
            term.condense_rates::<2>(&scalar(previous), 2),
            Err(CondenseError::NonFinite)
        );
    }
    let skewed = TrackingTerm {
        weight: Mat {
            data: [[1.0, 0.25], [0.0, 1.0]],
        },
        reference: Mat { data: [[0.0]; 2] },
    };
    assert_eq!(
        skewed.condense_rates::<2>(&skewed.reference, 1),
        Err(CondenseError::NonSymmetricWeight)
    );
}

#[test]
fn zero_input_dimension_is_rejected_for_any_horizon() {
    let term = TrackingTerm::<0> {
        weight: Mat { data: [] },
        reference: Mat { data: [] },
    };
    for horizon in [1, 0, usize::MAX] {
        assert_eq!(
            term.condense_rates::<1>(&term.reference, horizon),
            Err(CondenseError::Prediction(PredictionError::ZeroDimension))
        );
    }
}
