use aegis_linalg::Mat;
use aegis_mpc::{
    shift_controls, BoxBounds, LinearModel, PredictionMap, RecedingError, RecedingHorizon,
    RecedingSettings, RecedingStatus, TrackingTerm,
};
use aegis_qp::{AdmmBounds, AdmmIterates, AdmmPrimal, AdmmSolveError, QpProblem};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn model() -> LinearModel<1, 1> {
    LinearModel {
        a: scalar(1.0),
        b: scalar(1.0),
        offset: scalar(0.0),
    }
}

fn tracking(weight: f64, reference: f64) -> TrackingTerm<1> {
    TrackingTerm {
        weight: scalar(weight),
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
