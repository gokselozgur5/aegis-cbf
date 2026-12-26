use aegis_linalg::Mat;
use aegis_mpc::{BoxBounds, LinearModel, PredictionMap};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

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
    let model = LinearModel {
        a: scalar(1.0),
        b: scalar(1.0),
        offset: scalar(0.0),
    };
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

    let bounds = |lower, upper| BoxBounds {
        lower: scalar(lower),
        upper: scalar(upper),
    };
    let map = PredictionMap::<1, 1, 2, 2>::new(&scalar(0.0), &[model; 2]).unwrap();
    let condensed = map
        .condense_bounds::<8>(&[bounds(-10.0, 1.5); 2], &[bounds(-1.0, 1.0); 2])
        .unwrap();
    assert_eq!(condensed.active_rows, ROWS.len());
    let left = condensed.a.matmul(&Mat { data: [[u0], [u1]] }).unwrap();
    let margins: [f64; 8] = core::array::from_fn(|i| condensed.b.data[i][0] - left.data[i][0]);
    assert_eq!(margins, slack);
    expected
}

#[test]
fn active_terminal_state_bound_is_feasible() {
    assert_eq!(violations([1.0, 0.5]), []);
}
