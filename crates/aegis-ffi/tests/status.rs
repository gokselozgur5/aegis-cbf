use aegis_cbf::fallback::{FallbackReason, FilterOutcome};
use aegis_ffi::ShieldStatus;
use aegis_linalg::{AegisError, Mat};
use aegis_qp::ActiveSetError;

#[test]
fn filter_outcomes_match_stable_c_values() {
    use FallbackReason::*;

    let control = Mat { data: [[0.0]] };
    assert_eq!(
        ShieldStatus::from(&FilterOutcome::Optimal(control)) as i32,
        0
    );

    for (reason, expected) in [
        (NonFiniteInput, 2),
        (PrimalInfeasible, 3),
        (FeasibleStartLimit, 4),
        (IterationLimit, 4),
        (RowCapacityExceeded, 2),
        (
            SolveFailed(ActiveSetError::Certificate(
                AegisError::KktResidualViolation,
            )),
            1,
        ),
        (ControlOutOfBounds, 1),
    ] {
        let outcome = FilterOutcome::FallbackBraking { control, reason };
        assert_eq!(ShieldStatus::from(&outcome) as i32, expected, "{reason:?}");
    }
}
