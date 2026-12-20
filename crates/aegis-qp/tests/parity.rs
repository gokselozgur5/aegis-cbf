use aegis_linalg::Mat;
use aegis_qp::QpProblem;

const SEED: u32 = 0x5041_5231;

fn sample(state: &mut u32) -> f64 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (f64::from(*state >> 28) - 8.0) / 4.0
}

fn seeded_problem(state: &mut u32) -> QpProblem<2, 3> {
    let off = 0.25 * sample(state);
    let h00 = 3.0 + sample(state).abs();
    let h11 = 3.0 + sample(state).abs();
    let row = |state: &mut u32| {
        let value = [sample(state), sample(state)];
        if value[0].abs() + value[1].abs() < 0.5 {
            [1.0, 0.0]
        } else {
            value
        }
    };
    QpProblem {
        h: Mat {
            data: [[h00, off], [off, h11]],
        },
        c: Mat {
            data: [[sample(state)], [sample(state)]],
        },
        a: Mat {
            data: [row(state), row(state), row(state)],
        },
        b: Mat {
            data: [[2.0], [2.5], [3.0]],
        },
        active_rows: 3,
    }
}

#[test]
fn seeded_problems_are_well_conditioned() {
    let mut state = SEED;
    for _ in 0..16 {
        let problem = seeded_problem(&mut state);
        let det = problem.h.data[0][0] * problem.h.data[1][1]
            - problem.h.data[0][1] * problem.h.data[1][0];
        assert!(det > 8.0);
        assert!(problem.b.data.iter().all(|[bound]| *bound > 0.0));
    }
}
