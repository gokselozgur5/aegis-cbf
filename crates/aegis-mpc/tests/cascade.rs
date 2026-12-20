use aegis_linalg::Mat;
use aegis_mpc::{BoxBounds, LinearModel, RecedingHorizon, RecedingSettings, TrackingTerm};

const A: f64 = 1.2;
const B: f64 = 1.0;
const U_MAX: f64 = 1.0;
const X_MAX: f64 = 1.0;
const STEPS: usize = 8;
const TOL: f64 = 1e-6;

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn plant() -> LinearModel<1, 1> {
    LinearModel {
        a: scalar(A),
        b: scalar(B),
        offset: scalar(0.0),
    }
}

fn tracking(reference: f64) -> TrackingTerm<1> {
    TrackingTerm {
        weight: scalar(1.0),
        reference: scalar(reference),
    }
}

fn limits(lower: f64, upper: f64) -> BoxBounds<1> {
    BoxBounds {
        lower: scalar(lower),
        upper: scalar(upper),
    }
}

fn settings() -> RecedingSettings {
    RecedingSettings {
        rho: 1.0,
        sigma: 1.0,
        tolerance: 1e-6,
        max_iter: 400,
    }
}

fn controller(reference: f64) -> RecedingHorizon<1, 1, 2, 2, 8> {
    RecedingHorizon::new(
        &[plant(); 2],
        &[tracking(reference); 2],
        &[tracking(0.0); 2],
        tracking(reference),
        &[limits(-8.0, 8.0); 2],
        &[limits(-U_MAX, U_MAX); 2],
        settings(),
    )
    .unwrap()
}

fn independent_step(state: f64, input: f64) -> f64 {
    A * state + B * input
}

fn recorded_envelope(state: f64) -> [(f64, f64); 4] {
    [
        (1.0, U_MAX),
        (-1.0, U_MAX),
        (B, X_MAX - A * state),
        (-B, X_MAX + A * state),
    ]
}

fn hard_filter(state: f64, nominal: f64) -> f64 {
    let mut lower = f64::NEG_INFINITY;
    let mut upper = f64::INFINITY;
    for (coeff, bound) in recorded_envelope(state) {
        if coeff > 0.0 {
            upper = upper.min(bound / coeff);
        } else {
            lower = lower.max(bound / coeff);
        }
    }
    assert!(
        lower <= upper + TOL,
        "empty envelope at state {state}: [{lower}, {upper}]"
    );
    nominal.clamp(lower, upper)
}
