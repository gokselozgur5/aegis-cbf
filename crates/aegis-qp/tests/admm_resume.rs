use aegis_linalg::Mat;
use aegis_qp::{AdmmBounds, AdmmIterates, AdmmPrimal, AdmmResumeError, AdmmState, QpProblem};

fn col(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

#[test]
fn split_budget_matches_one_uninterrupted_trajectory() {
    let problem = QpProblem {
        h: col(2.0),
        c: col(-3.0),
        a: col(2.0),
        b: col(1.0),
        active_rows: 1,
    };
    let bounds = AdmmBounds {
        lower: col(f64::NEG_INFINITY),
        upper: problem.b,
    };
    let zero = AdmmIterates {
        x: col(0.0),
        z: col(0.0),
        u: col(0.0),
    };
    let cold = AdmmState::cold(zero, 1, 3.0, 0.5);
    let mut uninterrupted = AdmmPrimal::default();
    let full = match uninterrupted.resume(&problem, &bounds, (3.0, 0.5), 1e-6, 8, cold) {
        Ok(solution) => (solution.iterates, solution.residuals, solution.iterations),
        Err(AdmmResumeError::IterationLimitReached { state }) => {
            (state.iterates, state.residuals, state.iterations)
        }
        other => panic!("unexpected uninterrupted result: {other:?}"),
    };
    let mut split = AdmmPrimal::default();
    let mid = match split.resume(&problem, &bounds, (3.0, 0.5), 1e-6, 3, cold) {
        Err(AdmmResumeError::IterationLimitReached { state }) => state,
        other => panic!("expected a partial first slice, got {other:?}"),
    };
    let continued = match split.resume(&problem, &bounds, (3.0, 0.5), 1e-6, 5, mid) {
        Ok(solution) => (solution.iterates, solution.residuals, solution.iterations),
        Err(AdmmResumeError::IterationLimitReached { state }) => {
            (state.iterates, state.residuals, state.iterations)
        }
        other => panic!("unexpected continued result: {other:?}"),
    };
    assert_eq!(continued, full);
}

#[test]
fn rejects_stale_state_without_mutating_the_new_problem() {
    let problem = QpProblem {
        h: col(2.0),
        c: col(-3.0),
        a: col(2.0),
        b: col(1.0),
        active_rows: 1,
    };
    let bounds = AdmmBounds {
        lower: col(f64::NEG_INFINITY),
        upper: problem.b,
    };
    let cold = AdmmState::cold(
        AdmmIterates {
            x: col(0.0),
            z: col(0.0),
            u: col(0.0),
        },
        1,
        3.0,
        0.5,
    );
    let mut resized = problem;
    resized.active_rows = 0;
    let before_resize = resized;
    let mut solver = AdmmPrimal::default();
    assert_eq!(
        solver.resume(&resized, &bounds, (3.0, 0.5), 1e-6, 2, cold),
        Err(AdmmResumeError::StaleState)
    );
    assert_eq!(resized, before_resize);

    let mut scaled = problem;
    let before_scale = scaled;
    assert_eq!(
        solver.resume(&scaled, &bounds, (4.0, 0.5), 1e-6, 2, cold),
        Err(AdmmResumeError::StaleState)
    );
    assert_eq!(scaled, before_scale);

    assert_eq!(
        solver.resume(&problem, &bounds, (3.0, 1.5), 1e-6, 2, cold),
        Err(AdmmResumeError::StaleState)
    );
    assert_eq!(problem.active_rows, 1);
}
