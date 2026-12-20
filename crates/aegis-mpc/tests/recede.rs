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

#[test]
fn first_input_and_shifted_warm_start_match_repeated_cold_solves() {
    let mut receding = controller();
    let mut state = 0.8;
    let mut previous: Option<[f64; 2]> = None;
    for _ in 0..4 {
        let cold = independent_cold(state);
        if let Some(previous_cold) = previous {
            let shifted = receding.shifted_warm_start().expect("plan");
            let expected = shift_controls(&[scalar(previous_cold[0]), scalar(previous_cold[1])], 2);
            assert!((shifted[0].data[0][0] - expected[0].data[0][0]).abs() < 1e-4);
            assert!((shifted[1].data[0][0] - expected[1].data[0][0]).abs() < 1e-4);
        }
        let first = receding.advance(&scalar(state)).unwrap().data[0][0];
        assert!((first - cold[0]).abs() < 1e-4);
        let plan = receding.plan().expect("plan");
        assert!((plan.controls[0].data[0][0] - cold[0]).abs() < 1e-4);
        assert!((plan.controls[1].data[0][0] - cold[1]).abs() < 1e-4);
        state += first;
        previous = Some(cold);
    }
}

#[test]
fn infeasible_update_invalidates_the_plan_and_exposes_status() {
    let mut receding = controller();
    receding.advance(&scalar(0.8)).unwrap();
    assert!(receding.plan().is_some());
    let error = receding.advance(&scalar(5.0)).unwrap_err();
    match error {
        RecedingError::Solver(AdmmSolveError::IterationLimitReached { residuals }) => {
            assert!(residuals.primal > 1e-6);
        }
        other => panic!("expected iteration-limit status, got {other:?}"),
    }
    assert!(receding.plan().is_none());
    assert!(receding.shifted_warm_start().is_none());
    assert_eq!(receding.status(), RecedingStatus::Failed(error));
}
