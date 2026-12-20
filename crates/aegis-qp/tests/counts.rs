use aegis_linalg::{AegisError, Mat};
use aegis_qp::QpProblem;

const SEED: u32 = 0x434e_5431;
const CASES: usize = 16;
const PHASE_ONE_CAP: usize = 32;

fn fail(case: usize, detail: &str) -> ! {
    panic!("seed {SEED:#010x}, first failing case {case}: {detail}");
}

fn phase_one_count(problem: &QpProblem<2, 3>, case: usize) -> usize {
    for budget in 0..=PHASE_ONE_CAP {
        match problem.feasible_start(budget) {
            Ok(_) => return budget,
            Err(AegisError::IterationLimitReached) => {}
            Err(error) => fail(case, &format!("phase one {error:?}")),
        }
    }
    fail(case, "phase one exhausted the recording cap");
}

fn sample(state: &mut u32) -> f64 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (f64::from(*state >> 28) - 8.0) / 4.0
}

fn seeded_problem(state: &mut u32) -> QpProblem<2, 3> {
    let x = 1.5 + 0.25 * sample(state);
    let y = -1.25 + 0.25 * sample(state);
    let h00 = 3.0 + sample(state).abs();
    let h11 = 3.0 + sample(state).abs();
    let off = 0.2 * sample(state);
    let slack = 0.75 + 0.25 * sample(state).abs();
    QpProblem {
        h: Mat {
            data: [[h00, off], [off, h11]],
        },
        c: Mat {
            data: [
                [-(h00 * (x + 1.0) + off * y)],
                [-(off * (x + 1.0) + h11 * y)],
            ],
        },
        a: Mat {
            data: [[1.0, 0.0], [-1.0, 0.0], [0.0, -1.0]],
        },
        b: Mat {
            data: [[x + slack], [-(x - slack)], [-(y - slack)]],
        },
        active_rows: 3,
    }
}

#[test]
fn seeded_count_problems_are_finite() {
    let mut state = SEED;
    for case in 0..CASES {
        let problem = seeded_problem(&mut state);
        problem.validate().unwrap_or_else(|error| {
            panic!("seed {SEED:#010x}, first failing case {case}: {error:?}")
        });
        assert_eq!(problem.h.data[0][1], problem.h.data[1][0]);
    }
}

#[test]
fn records_seeded_initialization_counts() {
    let mut state = SEED;
    let mut worst = 0;
    for case in 0..CASES {
        worst = worst.max(phase_one_count(&seeded_problem(&mut state), case));
    }
    assert!(worst >= 1 && worst <= PHASE_ONE_CAP, "worst init {worst}");
}
