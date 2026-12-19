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

fn assert_close<const R: usize, const C: usize>(actual: Mat<R, C>, expected: [[f64; C]; R]) {
    for (row, reference) in actual.data.iter().zip(expected) {
        for (&value, target) in row.iter().zip(reference) {
            assert!((value - target).abs() < 1e-12, "{value} != {target}");
        }
    }
}

#[test]
fn matches_two_step_scalar_recurrence_with_terminal_cost() {
    let stages = [
        LqrStage {
            a: scalar(1.0),
            b: scalar(2.0),
            q: scalar(3.0),
            r: scalar(5.0),
        },
        LqrStage {
            a: scalar(2.0),
            b: scalar(1.0),
            q: scalar(1.0),
            r: scalar(2.0),
        },
    ];
    let output = finite_horizon_lqr::<1, 1, 3>(&stages, &scalar(2.0)).unwrap();

    // P2 = 2 gives K1 = -4/4 and P1 = 1 + 2 + 2 = 5.
    // P1 = 5 gives K0 = -10/25 and P0 = 3 + 0.2 + 0.8 = 4.
    assert_close(output.gains[1], [[-1.0]]);
    assert_close(output.values[1], [[5.0]]);
    assert_close(output.gains[0], [[-0.4]]);
    assert_close(output.values[0], [[4.0]]);
    assert_eq!(output.gains[2], scalar(0.0));
    assert_eq!(output.values[2], scalar(0.0));
}
