use aegis_cli::grid::Grid;
use aegis_cli::refine::{compare, RefineError, UnsafeCause};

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
