use aegis_cli::grid::Grid;
use aegis_cli::viability::viability_update;

const ACTIONS: [f64; 2] = [-1.0, 0.0];

fn line() -> Grid {
    Grid::new(&[0.0], &[7.0], &[1.0]).unwrap()
}

fn drift(x: &[f64], u: &f64) -> Vec<f64> {
    vec![x[0] + 2.0 + u]
}

fn below(end: usize) -> Vec<bool> {
    (0..8).map(|node| node < end).collect()
}

#[test]
fn one_update_is_the_enumerated_predecessor_set() {
    let next = viability_update(&line(), &below(8), &ACTIONS, drift).unwrap();
    assert_eq!(next, below(7));
}
