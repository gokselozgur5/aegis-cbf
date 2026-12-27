//! Work counts and residuals of the predictive step and of the current-input check.

use aegis_linalg::Mat;
use aegis_mpc::{BoxBounds, LinearModel, RecedingHorizon, RecedingSettings, TrackingTerm};

const A: f64 = 1.2;
const B: f64 = 1.0;
const U_MAX: f64 = 1.0;
const PLAN_X_MAX: f64 = 8.0;

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn controller(max_iter: usize, tolerance: f64) -> RecedingHorizon<1, 1, 2, 2, 8> {
    let plant = LinearModel {
        a: scalar(A),
        b: scalar(B),
        offset: scalar(0.0),
    };
    let tracking = |weight: f64, reference: f64| TrackingTerm {
        weight: scalar(weight),
        reference: scalar(reference),
    };
    let limits = |limit: f64| BoxBounds {
        lower: scalar(-limit),
        upper: scalar(limit),
    };
    RecedingHorizon::new(
        &[plant; 2],
        &[tracking(1.0, 2.0); 2],
        &[tracking(1.0, 0.0); 2],
        tracking(1.0, 2.0),
        &[limits(PLAN_X_MAX); 2],
        &[limits(U_MAX); 2],
        RecedingSettings {
            rho: 1.0,
            sigma: 1.0,
            tolerance,
            max_iter,
        },
    )
    .unwrap()
}
