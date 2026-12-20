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

fn controller() -> RecedingHorizon<1, 1, 2, 2, 8> {
    RecedingHorizon::new(
        &[model(); 2],
        &[tracking(1.0, 0.0); 2],
        &[tracking(1.0, 0.0); 2],
        tracking(1.0, 0.0),
        &[limits(-2.0, 2.0); 2],
        &[limits(-1.0, 1.0); 2],
        settings(),
    )
    .unwrap()
}

fn independent_cold(state: f64) -> [f64; 2] {
    let map = PredictionMap::<1, 1, 2, 2>::new(&scalar(state), &[model(); 2]).unwrap();
    let cost = map
        .condense_cost(
            &[tracking(1.0, 0.0); 2],
            &[tracking(1.0, 0.0); 2],
            &tracking(1.0, 0.0),
        )
        .unwrap();
    let bounds = map
        .condense_bounds::<8>(&[limits(-2.0, 2.0); 2], &[limits(-1.0, 1.0); 2])
        .unwrap();
    let problem = QpProblem {
        h: cost.hessian,
        c: cost.linear,
        a: bounds.a,
        b: bounds.b,
        active_rows: bounds.active_rows,
    };
    let solution = AdmmPrimal::default()
        .solve(
            &problem,
            &AdmmBounds {
                lower: Mat {
                    data: [[f64::NEG_INFINITY]; 8],
                },
                upper: problem.b,
            },
            (1.0, 1.0),
            1e-6,
            400,
            AdmmIterates {
                x: Mat { data: [[0.0]; 2] },
                z: Mat { data: [[0.0]; 8] },
                u: Mat { data: [[0.0]; 8] },
            },
        )
        .unwrap();
    [
        solution.iterates.x.data[0][0],
        solution.iterates.x.data[1][0],
    ]
}
