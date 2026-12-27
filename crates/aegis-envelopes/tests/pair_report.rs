use aegis_envelopes::local::{decide, snapshot, Body, LocalConfig};
use aegis_envelopes::pair_report::{evaluate_pair, report, PairFlag, PairReportError};
use aegis_envelopes::share::ShareError;

fn body(id: u32, x: f64, vx: f64) -> Body {
    Body {
        id,
        position: [x, 0.0, 0.0],
        velocity: [vx, 0.0, 0.0],
        weight: 1.0,
    }
}

fn config() -> LocalConfig {
    LocalConfig {
        radius: 0.5,
        alpha: 1.0,
        dt: 0.1,
        lower: [-2.0; 3],
        upper: [2.0; 3],
        max_iter: 32,
    }
}

#[test]
fn evaluates_both_accepted_inputs_against_one_shared_pre_step_snapshot() {
    let snap = snapshot::<4>(&[body(1, -1.0, 1.0), body(2, 1.0, -1.0), body(3, 0.0, 0.0)]).unwrap();
    let frozen = snap;
    let decisions = decide::<4, 12>(&snap, &[0, 1, 2], config()).unwrap();
    let reported = report::<4, 6>(&snap, &decisions, config()).unwrap();
    assert_eq!(snap, frozen);
    assert_eq!(reported.count(), 3);
    let pair = reported.pair(0).unwrap();
    assert_eq!((pair.i, pair.j), (1, 2));
    assert_eq!(pair.contribution_i, Some(1.125));
    assert_eq!(pair.contribution_j, Some(1.125));
    assert_eq!(pair.direct, 2.25);
    assert_eq!(pair.flag, PairFlag::Consistent);
    let next_delta = -0.98125 - 0.98125;
    assert_ne!(
        pair.direct,
        2.0 * next_delta * (0.1875 - (-0.1875)) + 3.60140625
    );
}

#[test]
fn compares_pair_sum_to_direct_inequality_and_flags_missing_or_inconsistent() {
    let snap = snapshot::<4>(&[body(1, -1.0, 1.0), body(2, 1.0, -1.0), body(3, 0.0, 0.0)]).unwrap();
    let decisions = decide::<4, 12>(&snap, &[0, 1, 2], config()).unwrap();
    let reported = report::<4, 6>(&snap, &decisions, config()).unwrap();
    for index in 0..reported.count() {
        let pair = reported.pair(index).unwrap();
        let sum = pair.contribution_i.unwrap() + pair.contribution_j.unwrap();
        assert!((sum - pair.direct).abs() <= 1e-7);
        assert!(pair.direct >= -1e-7);
        assert_eq!(pair.flag, PairFlag::Consistent);
    }
    let left = body(1, -1.0, 1.0);
    let right = body(2, 1.0, -1.0);
    let missing = evaluate_pair(left, right, Some([0.1875, 0.0, 0.0]), None, config()).unwrap();
    assert_eq!(missing.flag, PairFlag::Missing);
    let bad = evaluate_pair(
        left,
        right,
        Some([2.0, 0.0, 0.0]),
        Some([-2.0, 0.0, 0.0]),
        config(),
    )
    .unwrap();
    assert_eq!(bad.flag, PairFlag::Inconsistent);
    assert!(bad.direct < -1e-7);
}

#[test]
fn names_the_body_that_carries_non_finite_input() {
    let good = body(1, 0.0, 0.0);
    let bad_position = body(2, f64::NAN, 0.0);
    let mut bad_weight = good;
    bad_weight.weight = f64::NAN;
    for (left, right, id) in [(good, bad_position, 2), (bad_weight, body(2, 1.0, 0.0), 1)] {
        for (a, b) in [(left, right), (right, left)] {
            assert_eq!(
                evaluate_pair(a, b, None, None, config()),
                Err(PairReportError::NonFiniteInput { id })
            );
        }
    }
    let mut negative = good;
    negative.weight = -1.0;
    assert_eq!(
        evaluate_pair(negative, body(2, 1.0, 0.0), None, None, config()),
        Err(PairReportError::Share(ShareError::NegativeWeight))
    );
}

#[test]
fn accepts_a_consistent_pair_at_large_separation() {
    let mut other = body(2, 0.0, 0.0);
    other.weight = 2.0;
    let mut wide = config();
    wide.radius = 1.0;
    let zero = Some([0.0; 3]);
    let pair = evaluate_pair(body(1, 123_456.7, 0.0), other, zero, zero, wide).unwrap();
    assert!(pair.direct > 0.0);
    assert_eq!(pair.flag, PairFlag::Consistent);
}
