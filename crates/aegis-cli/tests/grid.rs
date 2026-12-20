use aegis_cli::grid::{Grid, GridError, MAX_GRID_CELLS};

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
    assert_eq!(samples.len(), 15);
    assert_eq!(samples[0], vec![-1.0, 0.0]);
    assert_eq!(samples[14], vec![1.0, 0.5]);
    for sample in samples {
        assert_eq!(sample.len(), 2);
        for (axis, value) in sample.iter().enumerate() {
            assert!(*value >= lower[axis] && *value <= upper[axis]);
        }
        grid.index_of(&sample).unwrap();
    }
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
