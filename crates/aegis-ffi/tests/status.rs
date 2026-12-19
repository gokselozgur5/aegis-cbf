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

#[test]
fn c_header_and_checked_decoding_match_the_status_table() {
    use aegis_ffi::UnknownStatusCode;

    let cases = [
        ("OPTIMAL", 0, ShieldStatus::Optimal),
        ("FALLBACK", 1, ShieldStatus::Fallback),
        ("INVALID_INPUT", 2, ShieldStatus::InvalidInput),
        ("INFEASIBLE", 3, ShieldStatus::Infeasible),
        ("EXHAUSTED", 4, ShieldStatus::Exhausted),
    ];
    let header = include_str!("../src/aegis.h");
    let definitions = header
        .lines()
        .filter_map(|line| line.strip_prefix("#define AEGIS_STATUS_"));

    assert_eq!(core::mem::size_of::<ShieldStatus>(), 4);
    assert_eq!(definitions.clone().count(), cases.len());
    for (name, code, status) in cases {
        let declaration = format!("{name} INT32_C({code})");
        assert!(definitions.clone().any(|line| line == declaration.as_str()));
        assert_eq!(status as i32, code);
        assert_eq!(ShieldStatus::try_from(code), Ok(status));
    }

    for code in [i32::MIN, -1, 5, i32::MAX] {
        assert_eq!(ShieldStatus::try_from(code), Err(UnknownStatusCode(code)));
    }
}
