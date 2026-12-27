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
const STEPS: usize = 8;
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

fn check_problem(state: f64, nominal: f64) -> QpProblem<1, 4> {
    QpProblem {
        h: scalar(1.0),
        c: ColVec { data: [[-nominal]] },
        a: Mat {
            data: [[1.0], [-1.0], [1.0], [-1.0]],
        },
        b: ColVec {
            data: [[U_MAX], [U_MAX], [X_MAX - A * state], [X_MAX + A * state]],
        },
        active_rows: 4,
    }
}

fn check(state: f64, nominal: f64) -> ActiveSetSolution<1, 4> {
    let solution = check_problem(state, nominal)
        .solve_active_set(CHECK_PHASE_ONE, CHECK_MAX_ITER)
        .unwrap();
    assert!(solution.residuals.passes(), "{:?}", solution.residuals);
    solution
}

/// Smallest `(search, phase_one)` budgets at which the check succeeds.
fn smallest_budgets(problem: &QpProblem<1, 4>) -> (usize, usize) {
    let search = (0..=CHECK_MAX_ITER)
        .find(|&k| problem.solve_active_set(CHECK_PHASE_ONE, k).is_ok())
        .expect("the reserved search budget succeeds");
    let phase_one = (0..=CHECK_PHASE_ONE)
        .find(|&p| problem.solve_active_set(p, search).is_ok())
        .expect("the reserved phase-one budget succeeds");
    (search, phase_one)
}

fn plan_violation(mut state: f64, controls: &[ColVec<1>; 2]) -> f64 {
    let mut worst = 0.0_f64;
    for control in controls {
        let input = control.data[0][0];
        state = A * state + B * input;
        worst = worst.max(input.abs() - U_MAX).max(state.abs() - PLAN_X_MAX);
    }
    worst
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

#[test]
fn trajectory_reports_work_counts_and_residuals() {
    let mut receding = controller(MAX_ITER, TOL);
    let mut state = 0.4;
    let mut iterations = [0; STEPS];
    let mut budgets = [(0, 0); STEPS];
    for (step, (count, budget)) in iterations.iter_mut().zip(&mut budgets).enumerate() {
        let nominal = receding.advance(&scalar(state)).unwrap().data[0][0];
        let plan = receding.plan().unwrap();
        *count = plan.iterations;
        assert!(*count <= MAX_ITER);
        let violation = plan_violation(state, &plan.controls);
        assert!(violation <= TOL, "step {step} violation {violation}");
        let solution = check(state, nominal);
        *budget = smallest_budgets(&check_problem(state, nominal));
        let (search, phase_one) = *budget;
        assert!((1..=4).contains(&search), "step {step} search {search}");
        println!(
            "step {step}: iterations {count}/{MAX_ITER}, plan violation {violation:e}, check {:?}, \
             smallest budgets: search {search}, phase one {phase_one}",
            solution.residuals
        );
        state = A * state + B * solution.primal.data[0][0];
        assert!(state.abs() <= X_MAX + TOL);
    }
    iterations.sort_unstable();
    println!(
        "target {}-{}, debug assertions {}, budgets: predictive {MAX_ITER}, check phase one \
         {CHECK_PHASE_ONE} and {CHECK_MAX_ITER} iterations",
        std::env::consts::ARCH,
        std::env::consts::OS,
        cfg!(debug_assertions)
    );
    println!(
        "steps {STEPS}, iterations min {} median {} max {}",
        iterations[0],
        (iterations[STEPS / 2 - 1] + iterations[STEPS / 2]) as f64 / 2.0,
        iterations[STEPS - 1]
    );
    let mut search = budgets.map(|budget| budget.0);
    let mut phase_one = budgets.map(|budget| budget.1);
    search.sort_unstable();
    phase_one.sort_unstable();
    println!(
        "check smallest budgets: search min {} max {}, phase one min {} max {}",
        search[0],
        search[STEPS - 1],
        phase_one[0],
        phase_one[STEPS - 1]
    );
}
