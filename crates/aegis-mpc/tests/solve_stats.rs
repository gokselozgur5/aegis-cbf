//! Work counts and residuals of the predictive step and of the current-input check.

use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{
    BoxBounds, LinearModel, RecedingError, RecedingHorizon, RecedingSettings, TrackingTerm,
};
use aegis_qp::{ActiveSetSolution, AdmmSolveError, QpProblem};

const A: f64 = 1.2;
const B: f64 = 1.0;
const U_MAX: f64 = 1.0;
const X_MAX: f64 = 1.0;
const PLAN_X_MAX: f64 = 8.0;
const TOL: f64 = 1e-6;
const MAX_ITER: usize = 400;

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

// The check owns these budgets; nothing the predictive step does changes them.
const CHECK_PHASE_ONE: usize = 16;
const CHECK_MAX_ITER: usize = 16;

fn check(state: f64, nominal: f64) -> ActiveSetSolution<1, 4> {
    let problem = QpProblem {
        h: scalar(1.0),
        c: ColVec { data: [[-nominal]] },
        a: Mat {
            data: [[1.0], [-1.0], [1.0], [-1.0]],
        },
        b: ColVec {
            data: [[U_MAX], [U_MAX], [X_MAX - A * state], [X_MAX + A * state]],
        },
        active_rows: 4,
    };
    let solution = problem
        .solve_active_set(CHECK_PHASE_ONE, CHECK_MAX_ITER)
        .unwrap();
    assert!(solution.residuals.passes(), "{:?}", solution.residuals);
    solution
}

#[test]
fn stalled_predictive_step_leaves_the_check_budget_intact() {
    let state = 0.4;
    let nominal = controller(MAX_ITER, TOL)
        .advance(&scalar(state))
        .unwrap()
        .data[0][0];
    let before = check(state, nominal).primal.data[0][0];

    let mut stalled = controller(1, 0.0);
    let outcome = stalled.advance(&scalar(state));
    assert!(matches!(
        outcome,
        Err(RecedingError::Solver(
            AdmmSolveError::IterationLimitReached { .. }
        ))
    ));
    assert!(stalled.plan().is_none());

    let after = check(state, nominal).primal.data[0][0];
    assert_eq!(after.to_bits(), before.to_bits());
}
