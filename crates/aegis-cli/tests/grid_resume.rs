use std::error::Error;

use aegis_cli::grid::{Grid, GridError};
use aegis_cli::viability::{
    checkpoint_viability, resume_viability, ResumeError, ViabilityError, ViabilityStatus,
};

const ACTIONS: [f64; 2] = [-1.0, 0.0];

fn hold(x: &[f64], u: &f64) -> Vec<f64> {
    vec![x[0] + u]
}

fn unreachable_step(_: &[f64], _: &f64) -> Vec<f64> {
    panic!("a rejected checkpoint must not be iterated")
}

#[test]
fn incompatible_inputs_are_rejected_despite_equal_cell_counts() {
    let fine = Grid::new(&[0.0], &[1.0], &[0.5]).unwrap();
    let coarse = Grid::new(&[0.0], &[2.0], &[1.0]).unwrap();
    assert_eq!(fine.cell_count(), coarse.cell_count());
    let saved = checkpoint_viability(&fine, &[true; 3], &ACTIONS, hold, 1).unwrap();
    let resume = |grid: &Grid, actions: &[f64]| {
        resume_viability(&saved, grid, actions, unreachable_step, 9).unwrap_err()
    };
    assert_eq!(resume(&coarse, &ACTIONS), ResumeError::GridMismatch);
    for actions in [&[-2.0, 0.0][..], &[-1.0, -0.5, 0.0]] {
        assert_eq!(resume(&fine, actions), ResumeError::ActionsMismatch);
    }
}

#[test]
fn a_resumed_run_matches_the_fresh_fixed_point_and_update_count() {
    let line = Grid::new(&[0.0], &[7.0], &[1.0]).unwrap();
    let drift = |x: &[f64], u: &f64| vec![x[0] + 2.0 + u];
    let all = [true; 8];
    let fresh = checkpoint_viability(&line, &all, &ACTIONS, drift, 20).unwrap();
    assert_eq!(fresh.run().status, ViabilityStatus::FixedPoint);
    let stopped = checkpoint_viability(&line, &all, &ACTIONS, drift, 1).unwrap();
    assert_eq!(stopped.run().updates, 1);
    let resumed = resume_viability(&stopped, &line, &ACTIONS, drift, 20).unwrap();
    assert_eq!(resumed.run(), fresh.run());
    let again = resume_viability(&resumed, &line, &ACTIONS, drift, 20).unwrap();
    assert_eq!(again.run(), fresh.run());
    let spent = resume_viability(&stopped, &line, &ACTIONS, drift, 1).unwrap();
    assert_eq!(spent.run(), stopped.run());
}

#[test]
fn a_different_upper_bound_is_rejected_despite_equal_nodes() {
    let exact = Grid::new(&[0.0], &[2.0], &[1.0]).unwrap();
    let wider = Grid::new(&[0.0], &[2.4], &[1.0]).unwrap();
    assert_eq!(exact.samples(), wider.samples());
    let saved = checkpoint_viability(&exact, &[true; 3], &ACTIONS, hold, 1).unwrap();
    let rejected = resume_viability(&saved, &wider, &ACTIONS, unreachable_step, 9).unwrap_err();
    assert_eq!(rejected, ResumeError::GridMismatch);
}

#[test]
fn each_level_of_a_resume_error_is_the_source_of_the_one_above() {
    let grid = Grid::new(&[0.0], &[7.0], &[1.0]).unwrap();
    let nan = |_: &[f64], _: &f64| vec![f64::NAN];
    let error = checkpoint_viability(&grid, &[true; 8], &[0.0], nan, 1).unwrap_err();
    let inner = error
        .source()
        .and_then(|e| e.downcast_ref::<ViabilityError>());
    assert_eq!(inner, Some(&ViabilityError::Grid(GridError::NonFinite)));
    let root = inner.and_then(Error::source);
    let root = root.and_then(|e| e.downcast_ref::<GridError>());
    assert_eq!(root, Some(&GridError::NonFinite));

    let error = checkpoint_viability(&grid, &[true; 8], &[], hold, 1).unwrap_err();
    let inner = error
        .source()
        .and_then(|e| e.downcast_ref::<ViabilityError>());
    assert_eq!(inner, Some(&ViabilityError::NoActions));
    assert!(inner.and_then(Error::source).is_none());

    assert!(ResumeError::GridMismatch.source().is_none());
}
