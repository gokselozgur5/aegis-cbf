use aegis_cli::grid::{axis_nodes, Grid, GridError, MAX_GRID_CELLS};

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

#[test]
fn enumerates_admissible_controls_inside_the_actuator_box() {
    let lower = [-1.0, 0.0];
    let upper = [1.0, 0.5];
    let grid = Grid::new(&lower, &upper, &[0.5, 0.5]).unwrap();
    let samples = grid.samples().unwrap();
    assert_eq!(samples.len(), 10);
    assert_eq!(samples[0], vec![-1.0, 0.0]);
    assert_eq!(samples[9], vec![1.0, 0.5]);
    for sample in samples {
        assert_eq!(sample.len(), 2);
        for (axis, value) in sample.iter().enumerate() {
            assert!(*value >= lower[axis] && *value <= upper[axis]);
        }
        grid.index_of(&sample).unwrap();
    }
}

#[test]
fn keeps_inclusive_decimal_lattice_endpoints() {
    assert_eq!(axis_nodes(0.0, 4.3, 0.1).unwrap(), 44);
    let axis = Grid::new(&[0.0], &[4.3], &[0.1]).unwrap();
    assert_eq!(axis.cell_count(), 44);
    assert_eq!(axis.point(43).unwrap(), vec![4.3]);
    assert_eq!(axis.index_of(&[4.3]).unwrap(), 43);

    assert_eq!(axis_nodes(-4.3, 4.3, 0.1).unwrap(), 87);
    let box_axis = Grid::new(&[-4.3], &[4.3], &[0.1]).unwrap();
    assert_eq!(box_axis.cell_count(), 87);
    assert_eq!(box_axis.point(86).unwrap(), vec![4.3]);
    assert_eq!(box_axis.index_of(&[4.3]).unwrap(), 86);
}

#[test]
fn refuses_invalid_spacing() {
    for spacing in [0.0, -0.5, f64::NAN, f64::INFINITY] {
        let error = Grid::new(&[0.0], &[1.0], &[spacing]).unwrap_err();
        assert!(
            matches!(error, GridError::InvalidSpacing | GridError::NonFinite),
            "{spacing}: {error:?}"
        );
    }
    assert_eq!(
        Grid::new(&[0.0, 0.0], &[1.0, 1.0], &[0.5]).unwrap_err(),
        GridError::Length {
            expected: 2,
            actual: 1
        }
    );
}

#[test]
fn refuses_dimensions_whose_product_exceeds_the_storage_budget() {
    assert_eq!(
        Grid::new(&[0.0, 0.0], &[1000.0, 1000.0], &[1.0, 1.0]).unwrap_err(),
        GridError::StorageBudgetExceeded
    );
    let nodes = MAX_GRID_CELLS + 1;
    let upper = (nodes - 1) as f64;
    assert_eq!(
        Grid::new(&[0.0], &[upper], &[1.0]).unwrap_err(),
        GridError::StorageBudgetExceeded
    );
}

#[test]
fn reports_a_non_finite_coordinate_on_any_axis() {
    let grid = Grid::new(&[0.0, 0.0], &[1.0, 1.0], &[1.0, 1.0]).unwrap();
    for point in [[f64::NAN, 0.5], [0.5, f64::NAN], [0.5, f64::INFINITY]] {
        assert_eq!(
            grid.index_of(&point),
            Err(GridError::NonFinite),
            "{point:?}"
        );
    }
    assert_eq!(grid.index_of(&[0.5, 0.5]), Err(GridError::OffGrid));
    assert_eq!(
        grid.index_of(&[f64::NAN]),
        Err(GridError::Length {
            expected: 2,
            actual: 1
        })
    );
}

#[test]
fn refuses_a_spacing_that_rounds_neighbouring_nodes_together() {
    for (lower, upper, spacing) in [
        (1e16, 1e16 + 4.0, 1.0),
        (1e16, 1e16 + 6.0, 1.5),
        (0.1, 0.1, 1e-30),
    ] {
        assert_eq!(
            Grid::new(&[lower], &[upper], &[spacing]),
            Err(GridError::InvalidSpacing),
            "{lower} {upper} {spacing}"
        );
    }
    let grid = Grid::new(&[1e16], &[1e16 + 4.0], &[2.0]).unwrap();
    assert_eq!(grid.cell_count(), 3);
    for index in 0..3 {
        let point = grid.point(index).unwrap();
        assert_eq!(grid.index_of(&point), Ok(index));
    }
}

#[test]
fn finds_a_node_that_rounds_across_a_power_of_two() {
    let grid = Grid::new(&[9007199254740989.0], &[9007199254740992.0], &[1.24]).unwrap();
    assert_eq!(grid.cell_count(), 4);
    for index in 0..4 {
        let point = grid.point(index).unwrap();
        assert_eq!(grid.index_of(&point), Ok(index));
    }
    // Not a node: a tolerance-based match would wrongly accept it.
    assert_eq!(
        grid.index_of(&[9007199254740988.0]),
        Err(GridError::OffGrid)
    );
}
