use aegis_geom::{order_horizon, PolytopeError};

const BROKEN: Result<(), PolytopeError> = Err(PolytopeError::InconsistentSurface);

ed_cycle() {
    let [a, b, c] = [(0, 1), (1, 2), (2, 0)];
    let orders = [
        [a, b, c],
        [a, c, b],
        [b, a, c],
        [b, c, a],
        [c, a, b],
        [c, b, a],
    ];
    for mut edges in orders {
        let first = edges[0];
        assert_eq!(order_horizon(&mut edges), Ok(()));
        assert_eq!(edges[0], first);
        for (index, &(from, to)) in edges.iter().enumerate() {
            assert_eq!(to, (from + 1) % 3);
            assert_eq!(edges[(index + 1) % 3].0, to);
        }
    }
}

#[test]
fn two_loops_are_refused() {
    let mut edges = [(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3)];
    assert_eq!(order_horizon(&mut edges), BROKEN);
}

#[test]
fn repeated_edges_and_open_chains_are_refused() {
    assert_eq!(order_horizon(&mut [(0, 1), (0, 1), (1, 0)]), BROKEN);
    assert_eq!(order_horizon(&mut [(0, 1), (1, 2)]), BROKEN);
    assert_eq!(order_horizon(&mut [(0, 1), (1, 2), (2, 3)]), BROKEN);
    assert_eq!(order_horizon(&mut []), BROKEN);
    assert_eq!(order_horizon(&mut [(0, 1), (1, 0)]), BROKEN);
}

#[test]
fn a_loop_touching_itself_is_refused() {
    let mut edges = [(0, 1), (1, 2), (2, 0), (0, 3), (3, 4), (4, 0)];
    assert_eq!(order_horizon(&mut edges), BROKEN);
}
