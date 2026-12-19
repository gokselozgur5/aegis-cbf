use aegis_linalg::Mat;
use aegis_mpc::{finite_horizon_lqr, LqrStage};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

#[test]
fn preserves_control_cost_when_terminal_weight_dominates() {
    let stage = LqrStage {
        a: scalar(1.0),
        b: scalar(1.0),
        q: scalar(0.0),
        r: scalar(1.0),
    };
    let solution = finite_horizon_lqr::<1, 1, 1>(&[stage], &scalar(1e20)).unwrap();
    assert_eq!(solution.gains, [scalar(-1.0)]);
    assert_eq!(solution.values, [scalar(1.0)]);
}
