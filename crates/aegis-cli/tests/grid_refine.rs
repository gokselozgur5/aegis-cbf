use aegis_cli::grid::Grid;
use aegis_cli::refine::compare;

fn line(spacing: f64) -> Grid {
    Grid::new(&[0.0], &[2.0], &[spacing]).unwrap()
}

#[test]
fn changed_shared_node_is_located_by_position() {
    let fine = [true, true, false, true, true];
    let report = compare(&line(1.0), &[true; 3], &line(0.5), &fine).unwrap();
    assert_eq!(report.shared, 3);
    assert_eq!(report.resolution.len(), 1);
    let node = &report.resolution[0];
    assert_eq!((node.coarse, node.fine), (1, 2));
    assert_eq!(node.point, [1.0]);
}
