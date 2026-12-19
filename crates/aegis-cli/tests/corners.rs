use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_cli::scenario::load_scenario;
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

const CORNER: &str = r#"{
    "state_dim": 2, "input_dim": 2, "initial_state": [0, 0],
    "actuator_lower": [-2, -2], "actuator_upper": [3, 4],
    "braking": [-1.5, -2], "dt": 0.125, "steps": 4,
    "constraints": [[1, 1], [0, 1]], "constraint_limits": [2, 1]
}"#;

fn column(values: &[f64]) -> ColVec<2> {
    let [x, y] = values else {
        panic!("expected two components, got {values:?}");
    };
    Mat { data: [[*x], [*y]] }
}

#[test]
fn converges_at_intersecting_barriers() {
    let scenario = load_scenario(CORNER).expect("valid corner scenario");
    let (lower, upper) = scenario.actuator_bounds();
    let filter = BrakingFilter::new(column(lower), column(upper), column(scenario.braking()))
        .expect("valid braking configuration");
    let (rows, limits) = scenario.constraints();
    let mut a = [[0.0; 2]; 6];
    let mut b = [[0.0]; 6];
    // At the origin with x' = u, the barrier inequality is row * u <= limit.
    for (i, (row, &limit)) in rows.iter().zip(limits).enumerate() {
        a[i].copy_from_slice(row);
        b[i] = [limit];
    }
    let qp = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: column(&[-2.0, -3.0]),
        a: Mat { data: a },
        b: Mat { data: b },
        active_rows: rows.len(),
    };
    let outcome = filter.filter(&column(scenario.initial_state()), qp, 64, 64);
    let FilterOutcome::Optimal(control) = outcome else {
        panic!("zero drift: expected convergence, got {outcome:?}");
    };
    let [[x], [y]] = control.data;
    assert!((x + y - 2.0).abs() <= 1e-7, "{control:?}");
    assert!((y - 1.0).abs() <= 1e-7, "{control:?}");
}
