use aegis_cli::grid::{Grid, GridError};
use aegis_cli::viability::{
    checkpoint_viability, load_checkpoint, resume_viability, save_checkpoint, CheckpointFileError,
    ResumeError, MAX_CHECKPOINT_BYTES,
};
use serde_json::{json, Value};
use std::error::Error;

const ACTIONS: [f64; 2] = [-1.0, 0.0];

fn drift(x: &[f64], u: &f64) -> Vec<f64> {
    vec![x[0] + 2.0 + u]
}

fn line() -> Grid {
    Grid::new(&[0.0], &[7.0], &[1.0]).unwrap()
}

#[test]
fn every_stop_point_survives_a_round_trip() {
    let grid = line();
    let fresh = checkpoint_viability(&grid, &[true; 8], &ACTIONS, drift, 20).unwrap();
    for stop in 0..=fresh.run().updates {
        let saved = checkpoint_viability(&grid, &[true; 8], &ACTIONS, drift, stop).unwrap();
        let text = save_checkpoint(&saved).unwrap();
        drop(saved);
        let loaded = load_checkpoint(&text).unwrap();
        let resumed = resume_viability(&loaded, &grid, &ACTIONS, drift, 20).unwrap();
        assert_eq!(resumed.run(), fresh.run(), "stopped after {stop}");
    }
}

/// A valid stored checkpoint of three nodes, with one field replaced.
fn edited(field: &str, value: Value) -> Result<(), CheckpointFileError> {
    let grid = Grid::new(&[0.0], &[2.0], &[1.0]).unwrap();
    let saved = checkpoint_viability(&grid, &[true; 3], &ACTIONS, drift, 1).unwrap();
    let mut file: Value = serde_json::from_str(&save_checkpoint(&saved).unwrap()).unwrap();
    file[field] = value;
    load_checkpoint(&file.to_string()).map(drop)
}

#[test]
fn damaged_documents_are_refused() {
    use CheckpointFileError as E;
    assert!(matches!(
        edited("set", json!([true, true])),
        Err(E::MaskLength { .. })
    ));
    assert!(matches!(
        edited("counts", json!([2_000_000])),
        Err(E::CountMismatch)
    ));
    assert!(matches!(edited("upper", json!([2e6])), Err(E::Grid(_))));
    assert!(matches!(edited("spacing", json!([0.0])), Err(E::Grid(_))));
    assert!(matches!(
        edited("version", json!(2)),
        Err(E::Version { found: 2 })
    ));
    assert!(matches!(edited("extra", json!(0)), Err(E::Json(_))));
    assert!(matches!(
        edited("actions", json!([])),
        Err(E::ActionCount { actual: 0 })
    ));
    assert!(matches!(edited("actions", json!([null])), Err(E::Json(_))));
    for text in ["", "{", "[]", "null", "{}"] {
        assert!(matches!(load_checkpoint(text), Err(E::Json(_))), "{text}");
    }
    let long = " ".repeat(MAX_CHECKPOINT_BYTES + 1);
    assert!(matches!(load_checkpoint(&long), Err(E::TooLarge)));
}

#[test]
fn decimal_values_stay_exact_and_another_grid_is_rejected() {
    let fine = Grid::new(&[0.0], &[0.2], &[0.1]).unwrap();
    let coarse = Grid::new(&[0.0], &[2.0], &[1.0]).unwrap();
    assert_eq!(fine.cell_count(), coarse.cell_count());
    let saved = checkpoint_viability(&fine, &[true; 3], &[0.1], drift, 0).unwrap();
    let loaded = load_checkpoint(&save_checkpoint(&saved).unwrap()).unwrap();
    assert!(resume_viability(&loaded, &fine, &[0.1], drift, 9).is_ok());
    let other = resume_viability(&loaded, &coarse, &[0.1], drift, 9);
    assert_eq!(other.unwrap_err(), ResumeError::GridMismatch);
}

#[test]
fn a_non_finite_action_is_not_saved() {
    let saved = checkpoint_viability(&line(), &[true; 8], &[f64::NAN], drift, 0).unwrap();
    let refused = save_checkpoint(&saved);
    assert!(matches!(refused, Err(CheckpointFileError::NonFiniteAction)));
}

#[test]
fn the_inner_error_is_the_source() {
    let error = load_checkpoint("{").unwrap_err();
    let inner = error
        .source()
        .and_then(|e| e.downcast_ref::<serde_json::Error>());
    assert!(inner.is_some_and(serde_json::Error::is_eof));

    let error = edited("spacing", json!([0.0])).unwrap_err();
    let inner = error.source().and_then(|e| e.downcast_ref::<GridError>());
    assert_eq!(inner, Some(&GridError::InvalidSpacing));

    let error = edited("version", json!(2)).unwrap_err();
    assert!(error.source().is_none());
}
