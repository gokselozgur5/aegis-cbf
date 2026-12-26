use aegis_cbf::first_crossing::{first_crossing, Crossing, CrossingError};
use core::cell::Cell;

/// One classical RK4 step of `x' = f(t, x)`.
fn rk4(f: impl Fn(f64, f64) -> f64, t: f64, x: f64, dt: f64) -> f64 {
    let k1 = f(t, x);
    let k2 = f(t + 0.5 * dt, x + 0.5 * dt * k1);
    let k3 = f(t + 0.5 * dt, x + 0.5 * dt * k2);
    let k4 = f(t + dt, x + dt * k3);
    x + dt / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4)
}

#[test]
fn refines_a_sign_change_between_rk4_samples() {
    let step = |t| rk4(|_, _| -2.0, 0.0, 1.0, t);
    let samples = [(0.0, 1.0), (1.0, step(1.0))];
    assert_eq!(samples[1].1, -1.0);

    for (cap, max_width) in [(20, 1.0 / f64::from(1 << 20)), (0, 1.0)] {
        let calls = Cell::new(0);
        let margin = |t| {
            calls.set(calls.get() + 1);
            step(t)
        };
        let Ok(Some(Crossing::SignChange { before, after })) =
            first_crossing(&samples, margin, cap)
        else {
            panic!("expected a sign change");
        };
        assert!(before <= 0.5 && 0.5 <= after);
        assert!(after - before <= max_width);
        assert!(calls.get() <= cap);
        if cap == 0 {
            assert_eq!((before, after), (0.0, 1.0));
        }
    }
}

#[test]
fn marks_grazing_contact_apart_from_a_sign_change() {
    // h = (t - 1)^2, so h' = 2 (t - 1).
    let h = |t| rk4(|t, _| 2.0 * (t - 1.0), 0.0, 1.0, t);
    let samples = [(0.0, h(0.0)), (1.0, h(1.0)), (2.0, h(2.0))];
    assert_eq!(samples.map(|(_, value)| value), [1.0, 0.0, 1.0]);
    let grazing = Ok(Some(Crossing::Grazing { time: 1.0 }));
    assert_eq!(first_crossing(&samples, h, 20), grazing);
    assert_eq!(first_crossing(&samples[..2], h, 20), grazing);
}

#[test]
fn a_zero_sample_before_a_negative_one_is_a_sign_change() {
    let samples = [(0.0, 1.0), (1.0, 0.0), (2.0, 0.0), (3.0, -1.0)];
    assert_eq!(
        first_crossing(&samples, |_| 0.0, 0),
        Ok(Some(Crossing::SignChange {
            before: 2.0,
            after: 3.0
        }))
    );
}

#[test]
fn reports_positive_and_initially_negative_samples() {
    let positive = [(0.0, 1.0), (1.0, 0.5), (2.0, 2.0)];
    assert_eq!(first_crossing(&positive, |_| -1.0, 20), Ok(None));
    assert_eq!(first_crossing(&[], |_| -1.0, 20), Ok(None));
    assert_eq!(
        first_crossing(&[(3.0, -1.0), (4.0, 1.0)], |_| 1.0, 20),
        Ok(Some(Crossing::InitiallyNegative { time: 3.0 }))
    );
}

#[test]
fn rejects_nan_margins_and_unordered_times() {
    let nan_sample = [(0.0, 1.0), (1.0, f64::NAN), (2.0, -1.0)];
    let result = first_crossing(&nan_sample, |_| 1.0, 20);
    assert_eq!(result, Err(CrossingError::NanMargin { time: 1.0 }));

    let samples = [(0.0, 1.0), (1.0, -1.0)];
    let result = first_crossing(&samples, |_| f64::NAN, 20);
    assert_eq!(result, Err(CrossingError::NanMargin { time: 0.5 }));

    for time in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let samples = [(0.0, 1.0), (time, -1.0)];
        let result = first_crossing(&samples, |_| 1.0, 20);
        assert_eq!(result, Err(CrossingError::InvalidTime { index: 1 }));
    }
}

#[test]
fn a_negative_sample_after_a_grazing_contact_is_a_sign_change() {
    let samples = [(0.0, 1.0), (1.0, 0.0), (2.0, 1.0), (3.0, -1.0)];
    let Ok(Some(Crossing::SignChange { before, after })) =
        first_crossing(&samples, |t| 5.0 - 2.0 * t, 20)
    else {
        panic!("expected a sign change");
    };
    assert!((2.0..=2.5).contains(&before));
    assert!((2.5..=3.0).contains(&after));
}

#[test]
fn a_nan_sample_after_a_grazing_contact_is_an_error() {
    let samples = [(0.0, 1.0), (1.0, 0.0), (2.0, 1.0), (3.0, f64::NAN)];
    let result = first_crossing(&samples, |_| 1.0, 20);
    assert_eq!(result, Err(CrossingError::NanMargin { time: 3.0 }));
}

#[test]
fn the_first_contact_is_reported_when_no_sample_is_negative() {
    let samples = [(0.0, 1.0), (1.0, 0.0), (2.0, 1.0), (3.0, 0.0), (4.0, 1.0)];
    let grazing = Ok(Some(Crossing::Grazing { time: 1.0 }));
    assert_eq!(first_crossing(&samples[..3], |_| 1.0, 20), grazing);
    assert_eq!(first_crossing(&samples, |_| 1.0, 20), grazing);
}
