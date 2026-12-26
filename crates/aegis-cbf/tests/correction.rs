use aegis_cbf::correction::{Correction, CorrectionReason};
use aegis_cbf::fallback::{FallbackReason, FilterOutcome};
use aegis_linalg::{ColVec, Mat};

fn vector<const N: usize>(values: [f64; N]) -> ColVec<N> {
    Mat {
        data: values.map(|value| [value]),
    }
}

#[test]
fn record_separates_projection_from_fallback_and_clears_on_update() {
    let (nominal, accepted) = (vector([2.0]), vector([0.5]));
    let mut record = Correction::new(nominal, &FilterOutcome::Optimal(accepted));
    assert_eq!((record.nominal, record.accepted), (nominal, accepted));
    assert_eq!(record.norm, 1.5);
    assert_eq!(record.reason, CorrectionReason::Projection);

    let reason = FallbackReason::IterationLimit;
    let control = accepted;
    record.update(nominal, &FilterOutcome::FallbackBraking { control, reason });
    assert_eq!(record.norm, 1.5);
    assert_eq!(record.reason, CorrectionReason::Fallback(reason));

    record.update(nominal, &FilterOutcome::Optimal(nominal));
    assert_eq!((record.nominal, record.accepted), (nominal, nominal));
    assert_eq!(record.norm, 0.0);
    assert_eq!(record.reason, CorrectionReason::Unchanged);
}

#[test]
fn norm_is_euclidean() {
    let outcome = FilterOutcome::Optimal(vector([0.0, 0.0]));
    assert_eq!(Correction::new(vector([3.0, 4.0]), &outcome).norm, 5.0);
}

#[test]
fn non_finite_nominal_is_never_unchanged_or_zero_norm() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let nominal = vector([value]);
        for accepted in [vector([0.5]), nominal] {
            let record = Correction::new(nominal, &FilterOutcome::Optimal(accepted));
            assert_eq!(record.reason, CorrectionReason::NonFinite);
            assert!(!record.norm.is_finite(), "{value}: {}", record.norm);
        }
        let reason = FallbackReason::NonFiniteInput;
        let control = vector([0.5]);
        let outcome = FilterOutcome::FallbackBraking { control, reason };
        let record = Correction::new(nominal, &outcome);
        assert_eq!(record.reason, CorrectionReason::Fallback(reason));
        assert!(!record.norm.is_finite(), "{value}: {}", record.norm);
    }
}

#[test]
fn norm_survives_differences_whose_squares_leave_the_range() {
    for scale in [1e200, 1e-200] {
        let outcome = FilterOutcome::Optimal(vector([0.0, 0.0]));
        let norm = Correction::new(vector([3.0 * scale, 4.0 * scale]), &outcome).norm;
        assert!((norm / scale - 5.0).abs() < 1e-12, "{scale}: {norm}");
    }
}
