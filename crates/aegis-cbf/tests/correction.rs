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
