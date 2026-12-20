use aegis_linalg::Mat;
use aegis_mpc::{finite_horizon_lqr, finite_horizon_lqr_into, LqrError, LqrStage};

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn stages() -> [LqrStage<1, 1>; 2] {
    [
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
    ]
}

fn recurrence(terminal: f64) -> ([f64; 2], [f64; 2]) {
    let mut next = terminal;
    let (mut gains, mut values) = ([0.0; 2], [0.0; 2]);
    for (index, stage) in stages().iter().enumerate().rev() {
        let (a, b) = (stage.a.data[0][0], stage.b.data[0][0]);
        let gain = -(b * next * a) / (stage.r.data[0][0] + b * next * b);
        let closed = a + b * gain;
        next = stage.q.data[0][0] + closed * next * closed + gain * stage.r.data[0][0] * gain;
        gains[index] = gain;
        values[index] = next;
    }
    (gains, values)
}

fn assert_match(terminal: f64) {
    let output = finite_horizon_lqr::<1, 1, 2>(&stages(), &scalar(terminal)).unwrap();
    let (gains, values) = recurrence(terminal);
    for index in 0..2 {
        assert!((output.gains[index].data[0][0] - gains[index]).abs() < 1e-12);
        assert!((output.values[index].data[0][0] - values[index]).abs() < 1e-12);
    }
}

#[test]
fn matches_zero_and_nonzero_terminal_weights() {
    assert_match(0.0);
    assert_match(2.0);
}

fn planar_stage() -> LqrStage<2, 1> {
    LqrStage {
        a: Mat {
            data: [[1.0, 0.1], [0.0, 1.0]],
        },
        b: Mat {
            data: [[0.0], [0.1]],
        },
        q: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        r: scalar(1.0),
    }
}

#[test]
fn rejects_nonsymmetric_terminal_before_overwriting_prior_gains() {
    let stage = planar_stage();
    let valid = Mat {
        data: [[2.0, 0.0], [0.0, 2.0]],
    };
    let mut solution = finite_horizon_lqr::<2, 1, 1>(&[stage], &valid).unwrap();
    let prior = solution;
    let terminal = Mat {
        data: [[1.0, 2.0], [0.0, 1.0]],
    };
    assert_eq!(
        finite_horizon_lqr_into::<2, 1, 1>(&[stage], &terminal, &mut solution),
        Err(LqrError::AsymmetricWeight)
    );
    assert_eq!(solution, prior);
}
