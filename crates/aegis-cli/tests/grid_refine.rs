use std::error::Error;

use aegis_cli::grid::{Grid, GridError};
use aegis_cli::refine::{compare, RefineError, Refinement, UnsafeCause};
use aegis_cli::viability::unsafe_causes;

fn line(spacing: f64) -> Grid {
    Grid::new(&[0.0], &[2.0], &[spacing]).unwrap()
}

#[test]
fn changed_shared_node_is_located_by_position() {
    let fine = [true, true, false, true, true];
    let report = compare(&line(1.0), &[true; 3], &line(0.5), &fine, &[None; 5]).unwrap();
    assert_eq!(report.shared, 3);
    assert_eq!(report.resolution.len(), 1);
    let node = &report.resolution[0];
    assert_eq!((node.coarse, node.fine), (1, 2));
    assert_eq!(node.point, [1.0]);
    assert!(report.out_of_domain.is_empty() && report.missing_control.is_empty());
}

#[test]
fn unsafe_causes_are_not_resolution_changes() {
    let fine = [false, true, true, true, false];
    let mut causes = [None; 5];
    causes[0] = Some(UnsafeCause::OutOfDomain);
    causes[4] = Some(UnsafeCause::MissingControl);
    let report = compare(&line(1.0), &[true; 3], &line(0.5), &fine, &causes).unwrap();
    assert!(report.resolution.is_empty());
    assert_eq!(report.out_of_domain.len(), 1);
    assert_eq!(report.out_of_domain[0].coarse, 0);
    assert_eq!(report.missing_control.len(), 1);
    assert_eq!(report.missing_control[0].coarse, 2);
}

#[test]
fn grids_that_do_not_nest_are_rejected() {
    let coarse = line(1.0);
    for spacing in [0.8, 0.4, 2.0] {
        let fine = line(spacing);
        let mask = vec![true; fine.cell_count()];
        let causes = vec![None; fine.cell_count()];
        let error = compare(&coarse, &[true; 3], &fine, &mask, &causes).unwrap_err();
        assert_eq!(error, RefineError::Spacing { axis: 0 }, "spacing {spacing}");
    }
    for (lower, upper) in [(0.0, 3.0), (-1.0, 2.0)] {
        let fine = Grid::new(&[lower], &[upper], &[0.5]).unwrap();
        let mask = vec![true; fine.cell_count()];
        let causes = vec![None; fine.cell_count()];
        let error = compare(&coarse, &[true; 3], &fine, &mask, &causes).unwrap_err();
        assert_eq!(error, RefineError::Bounds { axis: 0 });
    }
}

#[test]
fn inconsistent_inputs_are_rejected() {
    let (coarse, fine) = (line(1.0), line(0.5));
    let short = compare(&coarse, &[true; 2], &fine, &[true; 5], &[None; 5]);
    let length = RefineError::Length {
        expected: 3,
        actual: 2,
    };
    assert_eq!(short.unwrap_err(), length);
    let causes = [Some(UnsafeCause::MissingControl); 5];
    let safe = compare(&coarse, &[true; 3], &fine, &[true; 5], &causes);
    assert_eq!(safe.unwrap_err(), RefineError::SafeWithCause { index: 0 });
}

#[test]
fn rounded_multiples_still_share_nodes() {
    let coarse = Grid::new(&[0.0], &[0.9], &[0.3]).unwrap();
    let fine = Grid::new(&[0.0], &[0.9], &[0.1]).unwrap();
    let report = compare(&coarse, &[true; 4], &fine, &[true; 10], &[None; 10]).unwrap();
    assert_eq!(report.shared, 4);
    assert!(report.resolution.is_empty());
}

#[test]
fn planar_changes_record_whether_they_touch_the_boundary() {
    let coarse = Grid::new(&[0.0, 0.0], &[2.0, 2.0], &[1.0, 1.0]).unwrap();
    let fine = Grid::new(&[0.0, 0.0], &[2.0, 2.0], &[0.5, 1.0]).unwrap();
    let mut before = [true; 9];
    before[0] = false;
    let after = vec![false; 15];
    let report = compare(&coarse, &before, &fine, &after, &[None; 15]).unwrap();
    let flags: Vec<_> = report
        .resolution
        .iter()
        .map(|node| (node.coarse, node.fine, node.on_boundary))
        .collect();
    assert_eq!(flags.len(), 8);
    assert_eq!(flags[0], (1, 1, true));
    assert_eq!(flags[2], (3, 6, true));
    assert_eq!(flags[3], (4, 7, false));
    assert_eq!(report.boundary_changes(), 2);
}

/// Compares two one-axis grids, each `(lower, upper, spacing)`, with all nodes safe.
fn all_safe(coarse: [f64; 3], fine: [f64; 3]) -> Result<Refinement, RefineError> {
    let grid = |[lower, upper, spacing]: [f64; 3]| Grid::new(&[lower], &[upper], &[spacing]);
    let (coarse, fine) = (grid(coarse).unwrap(), grid(fine).unwrap());
    let before = vec![true; coarse.cell_count()];
    let after = vec![true; fine.cell_count()];
    compare(&coarse, &before, &fine, &after, &vec![None; after.len()])
}

#[test]
fn different_upper_bounds_are_rejected_when_the_last_nodes_agree() {
    let error = all_safe([0.0, 2.0, 1.0], [0.0, 2.4, 0.5]).unwrap_err();
    assert_eq!(error, RefineError::Bounds { axis: 0 });
}

#[test]
fn equal_bounds_are_accepted_when_the_last_nodes_differ() {
    for (upper, wide, narrow, shared) in
        [(2.5, 1.0, 0.5, 3), (1.0, 0.3, 0.1, 4), (0.6, 0.2, 0.1, 3)]
    {
        let report = all_safe([0.0, upper, wide], [0.0, upper, narrow]).unwrap();
        assert_eq!(report.shared, shared, "upper {upper}, spacing {wide}");
    }
}

#[test]
fn spacing_ratio_holds_far_from_the_origin() {
    let upper = 1e5 + 1.0;
    let report = all_safe([1e5, upper, 0.002], [1e5, upper, 0.001]).unwrap();
    assert_eq!(report.shared, 501);
}

#[test]
fn coarse_node_missing_from_the_fine_grid_is_reported() {
    let report = all_safe([0.0, 0.6, 0.3], [0.0, 0.6, 0.1]).unwrap();
    assert_eq!(report.shared, 2);
    assert_eq!(report.unmatched, [2]);
}

fn shifted(x: &[f64], offset: &f64) -> Vec<f64> {
    vec![x[0] + offset]
}

#[test]
fn unsafe_cause_is_set_only_when_every_action_leaves_the_bounds() {
    let causes = |set: [bool; 3], actions: &[f64]| {
        unsafe_causes(&line(1.0), &set, actions, shifted).unwrap()
    };
    let out = Some(UnsafeCause::OutOfDomain);
    assert_eq!(causes([true, true, false], &[1.0]), [None, None, out]);
    assert_eq!(causes([false, true, true], &[0.5]), [None; 3]);
    assert_eq!(causes([true, true, false], &[1.0, -1.0]), [None; 3]);
}

#[test]
fn no_actions_is_missing_control_outside_the_set() {
    let causes = unsafe_causes(&line(1.0), &[false, true, false], &[], shifted);
    let missing = Some(UnsafeCause::MissingControl);
    assert_eq!(causes.unwrap(), [missing, None, missing]);
}

#[test]
fn derived_causes_are_accepted_by_compare() {
    let fine = [true, true, true, true, false];
    let causes = unsafe_causes(&line(0.5), &fine, &[0.5], shifted).unwrap();
    let report = compare(&line(1.0), &[true; 3], &line(0.5), &fine, &causes).unwrap();
    assert_eq!(report.out_of_domain.len(), 1);
    assert_eq!(report.out_of_domain[0].fine, 4);
    assert!(report.resolution.is_empty());
}

#[test]
fn a_node_rounded_past_the_upper_bound_is_inside_the_domain() {
    let grid = Grid::new(&[0.0], &[1.7], &[0.1]).unwrap();
    assert!(grid.point(17).unwrap()[0] > 1.7);
    let mut set = [true; 18];
    set[17] = false;
    let causes = unsafe_causes(&grid, &set, &[0.0], shifted);
    assert_eq!(causes.unwrap(), [None; 18]);
}

#[test]
fn a_rounded_last_node_stays_inside_when_another_axis_is_between_nodes() {
    let grid = Grid::new(&[0.0, 0.0], &[1.7, 1.0], &[0.1, 1.0]).unwrap();
    let up = |x: &[f64], offset: &f64| vec![x[0], x[1] + offset];
    let causes = unsafe_causes(&grid, &[false; 36], &[0.5], up).unwrap();
    assert_eq!(causes[34], None);
    assert_eq!(causes[35], Some(UnsafeCause::OutOfDomain));
}

#[test]
fn a_refine_grid_error_is_the_source() {
    let error = RefineError::from(GridError::OffGrid);
    let inner = error.source().and_then(|e| e.downcast_ref::<GridError>());
    assert_eq!(inner, Some(&GridError::OffGrid));
    assert!(RefineError::Spacing { axis: 0 }.source().is_none());
}
