use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

const SEED: u32 = 0x4b4b_5431;

fn sample(state: &mut u32) -> f64 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (f64::from(*state >> 28) - 8.0) / 4.0
}

fn certificate(state: &mut u32) -> (QpProblem<2, 3>, ColVec<2>, ColVec<3>) {
    let [x, y, h0, h1, u, v, a00, a01, a10, a11, a20, a21, slack] =
        core::array::from_fn(|_| sample(state));
    let (h0, h1, u, v, slack) = (h0 + 3.0, h1 + 3.0, u + 3.0, v + 3.0, slack + 3.0);
    let c0 = -(h0 * x + a00 * u + a10 * v);
    let c1 = -(h1 * y + a01 * u + a11 * v);
    let b0 = a00 * x + a01 * y;
    let b1 = a10 * x + a11 * y;
    let b2 = a20 * x + a21 * y + slack;
    let z = Mat { data: [[x], [y]] };
    let lambda = Mat {
        data: [[u], [v], [0.0]],
    };
    let qp = QpProblem {
        h: Mat {
            data: [[h0, 0.0], [0.0, h1]],
        },
        c: Mat { data: [[c0], [c1]] },
        a: Mat {
            data: [[a00, a01], [a10, a11], [a20, a21]],
        },
        b: Mat {
            data: [[b0], [b1], [b2]],
        },
        active_rows: 3,
    };
    (qp, z, lambda)
}

#[test]
fn seeded_optimality_certificate_passes() {
    let mut state = SEED;
    let (qp, z, lambda) = certificate(&mut state);
    assert!(qp.kkt_residuals(&z, &lambda).unwrap().passes());
}
