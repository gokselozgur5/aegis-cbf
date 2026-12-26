use aegis_cli::grid::{Grid, GridError};
use aegis_cli::viability::{iterate_viability, viability_update, ViabilityError, ViabilityStatus};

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

#[test]
fn set_shrinks_one_node_per_update_to_an_empty_fixed_point() {
    let mut set = below(8);
    for end in (0..8).rev() {
        set = viability_update(&line(), &set, &ACTIONS, drift).unwrap();
        assert_eq!(set, below(end));
    }
    let run = iterate_viability(&line(), &below(8), &ACTIONS, drift, 20).unwrap();
    assert_eq!(run.set, below(0));
    assert_eq!(run.updates, 9);
    assert_eq!(run.status, ViabilityStatus::FixedPoint);
}

#[test]
fn update_limit_stops_with_its_own_status() {
    for (limit, end) in [(0, 8), (3, 5), (8, 0)] {
        let run = iterate_viability(&line(), &below(8), &ACTIONS, drift, limit).unwrap();
        assert_eq!(run.set, below(end));
        assert_eq!(run.updates, limit);
        assert_eq!(run.status, ViabilityStatus::LimitReached);
    }
}

#[test]
fn successors_outside_or_between_nodes_are_unsafe() {
    for offset in [8.0, -8.0, 0.5] {
        let next = viability_update(&line(), &below(8), &[offset], |x, u| vec![x[0] + u]);
        assert_eq!(next.unwrap(), below(0), "offset {offset}");
    }
}

#[test]
fn invalid_inputs_fail_even_without_an_update_budget() {
    let short = iterate_viability(&line(), &[true], &ACTIONS, drift, 0);
    let length = ViabilityError::SetLength {
        expected: 8,
        actual: 1,
    };
    assert_eq!(short.unwrap_err(), length);
    let idle = iterate_viability(&line(), &below(8), &[], drift, 0);
    assert_eq!(idle.unwrap_err(), ViabilityError::NoActions);
    let nan = viability_update(&line(), &below(8), &[f64::NAN], drift);
    assert_eq!(nan.unwrap_err(), ViabilityError::Grid(GridError::NonFinite));
}
