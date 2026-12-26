use aegis_cli::grid::Grid;
use aegis_cli::viability::{checkpoint_viability, resume_viability, ResumeError};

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
