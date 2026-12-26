/// Stage and quantity of an upper or lower bound in the unreduced problem.
type Row = (usize, &'static str);

/// Row order documented by `condense_bounds`.
const ROWS: [Row; 8] = [
    (0, "state upper"),
    (0, "state lower"),
    (0, "input upper"),
    (0, "input lower"),
    (1, "state upper"),
    (1, "state lower"),
    (1, "input upper"),
    (1, "input lower"),
];

/// Violated rows of `x+ = x + u`, `x0 = 0`, `|u| <= 1`, `-10 <= x <= 1.5`.
fn violations([u0, u1]: [f64; 2]) -> Vec<Row> {
    let (x1, x2) = (u0, u0 + u1);
    let slack = [
        1.5 - x1,
        x1 + 10.0,
        1.0 - u0,
        u0 + 1.0,
        1.5 - x2,
        x2 + 10.0,
        1.0 - u1,
        u1 + 1.0,
    ];
    let expected: Vec<Row> = (0..8)
        .filter(|&i| slack[i] < 0.0)
        .map(|i| ROWS[i])
        .collect();

    expected
}

#[test]
fn active_terminal_state_bound_is_feasible() {
    assert_eq!(violations([1.0, 0.5]), []);
}
