use aegis_linalg::{AegisError, Mat};
use aegis_qp::{ActiveSetError, QpProblem};

const SEED: u32 = 0x434e_5431;
const CASES: usize = 16;
const PHASE_ONE_CAP: usize = 32;
const ACTIVE_CAP: usize = 64;
const RHO: f64 = 1.0;
const SIGMA: f64 = 1.0;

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

fn active_outer_count(problem: &QpProblem<2, 3>, phase_one: usize, case: usize) -> usize {
    for max_iter in 1..=ACTIVE_CAP {
        match problem.solve_active_set(phase_one, max_iter) {
            Ok(solution) => {
                if !solution.residuals.passes() {
                    fail(case, "active-set returned an uncertified candidate");
                }
                return max_iter;
            }
            Err(ActiveSetError::IterationLimitReached) => {}
            Err(error) => fail(case, &format!("active-set {error:?}")),
        }
    }
    fail(case, "active-set exhausted the recording cap");
}

fn admm_system(problem: &QpProblem<2, 3>) -> [[f64; 2]; 2] {
    let mut k = problem.h.data;
    k[0][0] += SIGMA;
    k[1][1] += SIGMA;
    for row in 0..problem.active_rows {
        let a0 = problem.a.data[row][0];
        let a1 = problem.a.data[row][1];
        k[0][0] += RHO * a0 * a0;
        k[0][1] += RHO * a0 * a1;
        k[1][0] += RHO * a1 * a0;
        k[1][1] += RHO * a1 * a1;
    }
    k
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
fn records_seeded_initialization_outer_and_inner_counts() {
    let mut state = SEED;
    let mut worst = [0_usize; 3];
    for case in 0..CASES {
        let problem = seeded_problem(&mut state);
        let init = phase_one_count(&problem, case);
        let outer = active_outer_count(&problem, init, case);
        worst[0] = worst[0].max(init);
        worst[1] = worst[1].max(outer);
        worst[2] = worst[2].max(outer);
    }
    assert!(worst[0] >= 1 && worst[1] >= 2, "worst counts {worst:?}");
    assert!(worst[0] <= PHASE_ONE_CAP && worst[1] <= ACTIVE_CAP);
}

#[test]
fn independent_admm_systems_are_nonsingular() {
    let mut state = SEED;
    for case in 0..CASES {
        let k = admm_system(&seeded_problem(&mut state));
        let det = k[0][0] * k[1][1] - k[0][1] * k[1][0];
        assert!(
            det.abs() > 1e-12,
            "seed {SEED:#010x}, first failing case {case}: det {det}"
        );
    }
}
