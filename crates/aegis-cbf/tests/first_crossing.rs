use aegis_cbf::first_crossing::{first_crossing, Crossing};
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
