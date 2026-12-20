use aegis_linalg::Mat;
use aegis_mpc::{BoxBounds, LinearModel, TrackingTerm};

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
