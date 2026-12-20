use aegis_cli::grid::Grid;

#[test]
fn round_trips_indices_on_a_small_analytic_domain() {
    let grid = Grid::new(&[0.0, -1.0], &[1.0, 1.0], &[0.5, 0.5]).unwrap();
    assert_eq!(grid.dimension(), 2);
    assert_eq!(grid.cell_count(), 15);
    assert_eq!(grid.point(0).unwrap(), vec![0.0, -1.0]);
    assert_eq!(grid.point(1).unwrap(), vec![0.0, -0.5]);
    assert_eq!(grid.point(5).unwrap(), vec![0.5, -1.0]);
    assert_eq!(grid.point(14).unwrap(), vec![1.0, 1.0]);
    for index in 0..grid.cell_count() {
        let point = grid.point(index).unwrap();
        assert_eq!(grid.index_of(&point).unwrap(), index);
    }
}
