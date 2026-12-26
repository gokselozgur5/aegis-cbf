use aegis_cli::grid::Grid;
use aegis_cli::viability::control_witnesses;

const ACTIONS: [f64; 2] = [1.0, -1.0];

fn line() -> Grid {
    Grid::new(&[0.0], &[2.0], &[1.0]).unwrap()
}

fn step(x: &[f64], action: &f64) -> Vec<f64> {
    vec![x[0] + action]
}

#[test]
fn witness_is_the_first_action_that_stays_in_the_set() {
    let witnesses = control_witnesses(&line(), &[true; 3], &ACTIONS, step);
    assert_eq!(witnesses.unwrap(), [Some(0), Some(0), Some(1)]);
}

#[test]
fn cells_outside_the_set_or_without_a_safe_action_have_no_witness() {
    let alone = control_witnesses(&line(), &[true, false, false], &[1.0], step);
    assert_eq!(alone.unwrap(), [None; 3]);
    for offset in [0.5, 3.0, -3.0] {
        let unsafe_ = control_witnesses(&line(), &[true; 3], &[offset], step);
        assert_eq!(unsafe_.unwrap(), [None; 3], "offset {offset}");
    }
}
