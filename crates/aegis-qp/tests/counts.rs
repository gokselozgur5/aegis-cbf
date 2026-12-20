use aegis_linalg::{AegisError, Mat};
use aegis_qp::{ActiveSetError, AdmmBounds, AdmmIterates, AdmmPrimal, AdmmSolveError, QpProblem};

const SEED: u32 = 0x434e_5431;
const CASES: usize = 16;
const PHASE_ONE_CAP: usize = 32;
const ACTIVE_CAP: usize = 64;
const RHO: f64 = 1.0;
const SIGMA: f64 = 1.0;
const ADMM_CAP: usize = 2_000;
const TOL: f64 = 1e-6;

fn inequality_bounds(problem: &QpProblem<2, 3>) -> AdmmBounds<3> {
    AdmmBounds {
        lower: Mat {
            data: [[f64::NEG_INFINITY]; 3],
        },
        upper: problem.b,
    }
}

fn zero_start() -> AdmmIterates<2, 3> {
    AdmmIterates {
        x: Mat { data: [[0.0]; 2] },
        z: Mat { data: [[0.0]; 3] },
        u: Mat { data: [[0.0]; 3] },
    }
}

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
    for &[a0, a1] in problem.a.data.iter().take(problem.active_rows) {
        k[0][0] += RHO * a0 * a0;
        k[0][1] += RHO * a0 * a1;
        k[1][0] += RHO * a1 * a0;
        k[1][1] += RHO * a1 * a1;
    }
    k
}

fn independent_admm_step(
    problem: &QpProblem<2, 3>,
    k: &[[f64; 2]; 2],
    x: [f64; 2],
    z: [f64; 3],
    u: [f64; 3],
) -> ([f64; 2], [f64; 3], [f64; 3]) {
    let det = k[0][0] * k[1][1] - k[0][1] * k[1][0];
    let mut rhs = [
        SIGMA * x[0] - problem.c.data[0][0],
        SIGMA * x[1] - problem.c.data[1][0],
    ];
    for row in 0..problem.active_rows {
        let weight = RHO * (z[row] - u[row]);
        rhs[0] += problem.a.data[row][0] * weight;
        rhs[1] += problem.a.data[row][1] * weight;
    }
    let next_x = [
        (k[1][1] * rhs[0] - k[0][1] * rhs[1]) / det,
        (k[0][0] * rhs[1] - k[1][0] * rhs[0]) / det,
    ];
    let mut next_z = z;
    let mut next_u = u;
    for row in 0..problem.active_rows {
        let ax = problem.a.data[row][0] * next_x[0] + problem.a.data[row][1] * next_x[1];
        let shifted = ax + u[row];
        next_z[row] = shifted.min(problem.b.data[row][0]);
        next_u[row] = shifted - next_z[row];
    }
    (next_x, next_z, next_u)
}

fn independent_admm_residuals(
    problem: &QpProblem<2, 3>,
    x: [f64; 2],
    z: [f64; 3],
    z_prev: [f64; 3],
) -> (f64, f64) {
    let mut primal: f64 = 0.0;
    for row in 0..problem.active_rows {
        let ax = problem.a.data[row][0] * x[0] + problem.a.data[row][1] * x[1];
        primal = primal.max((ax - z[row]).abs());
    }
    let mut dual: f64 = 0.0;
    for col in 0..2 {
        let mut value = 0.0;
        for row in 0..problem.active_rows {
            value += problem.a.data[row][col] * (z[row] - z_prev[row]);
        }
        dual = dual.max((RHO * value).abs());
    }
    (primal, dual)
}

fn independent_admm(problem: &QpProblem<2, 3>, max_iter: usize) -> Option<(usize, f64, f64)> {
    let k = admm_system(problem);
    let mut x = [0.0; 2];
    let mut z = [0.0; 3];
    let mut u = [0.0; 3];
    for iterations in 1..=max_iter {
        let z_prev = z;
        (x, z, u) = independent_admm_step(problem, &k, x, z, u);
        let (primal, dual) = independent_admm_residuals(problem, x, z, z_prev);
        if primal.is_finite() && dual.is_finite() && primal <= TOL && dual <= TOL {
            return Some((iterations, primal, dual));
        }
    }
    None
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
    let mut worst = [0_usize; 6];
    for case in 0..CASES {
        let problem = seeded_problem(&mut state);
        let init = phase_one_count(&problem, case);
        let outer = active_outer_count(&problem, init, case);
        let inner = outer;
        let Some((admm_outer, primal, dual)) = independent_admm(&problem, ADMM_CAP) else {
            fail(case, "independent ADMM exhausted the recording cap");
        };
        let solution = AdmmPrimal::default()
            .solve(
                &problem,
                &inequality_bounds(&problem),
                (RHO, SIGMA),
                TOL,
                ADMM_CAP,
                zero_start(),
            )
            .unwrap_or_else(|error| fail(case, &format!("ADMM {error:?}")));
        if solution.iterations != admm_outer {
            fail(case, "ADMM count diverged from the independent replay");
        }
        if (solution.residuals.primal - primal).abs() > 1e-9
            || (solution.residuals.dual - dual).abs() > 1e-9
        {
            fail(case, "ADMM residuals diverged from the independent replay");
        }
        if !solution.residuals.meets(TOL) {
            fail(case, "ADMM reported convergence without meeting tolerance");
        }
        worst[0] = worst[0].max(init);
        worst[1] = worst[1].max(outer);
        worst[2] = worst[2].max(outer);
        worst[3] = worst[3].max(inner);
        worst[4] = worst[4].max(admm_outer);
        worst[5] = worst[5].max(solution.iterations);
    }
    assert!(
        worst[0] >= 1 && worst[1] >= 2 && worst[3] >= 3 && worst[4] >= 2 && worst[5] >= 2,
        "worst counts {worst:?}"
    );
    assert!(
        worst[0] <= PHASE_ONE_CAP
            && worst[1] <= ACTIVE_CAP
            && worst[3] <= ACTIVE_CAP
            && worst[4] <= ADMM_CAP
            && worst[5] <= ADMM_CAP
    );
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

#[test]
fn independent_admm_step_stays_finite() {
    let mut state = SEED;
    let problem = seeded_problem(&mut state);
    let start = ([0.0; 2], [0.0; 3], [0.0; 3]);
    let (x, z, u) =
        independent_admm_step(&problem, &admm_system(&problem), start.0, start.1, start.2);
    assert!(x
        .iter()
        .chain(z.iter())
        .chain(u.iter())
        .all(|value| value.is_finite()));
    let (primal, dual) = independent_admm_residuals(&problem, x, z, [0.0; 3]);
    assert!(primal.is_finite() && dual.is_finite());
}

#[test]
fn independent_admm_records_seeded_outer_counts() {
    let mut state = SEED;
    let mut worst = 0;
    for case in 0..CASES {
        let Some((count, _, _)) = independent_admm(&seeded_problem(&mut state), ADMM_CAP) else {
            fail(case, "independent ADMM exhausted the recording cap");
        };
        worst = worst.max(count);
    }
    assert!((2..=ADMM_CAP).contains(&worst), "worst ADMM {worst}");
}

#[test]
fn admm_count_fixtures_use_inequality_bounds_and_zero_start() {
    let mut state = SEED;
    let problem = seeded_problem(&mut state);
    let bounds = inequality_bounds(&problem);
    let start = zero_start();
    assert_eq!(bounds.upper, problem.b);
    assert_eq!(start.x.data, [[0.0]; 2]);
    assert!(bounds
        .lower
        .data
        .iter()
        .all(|[value]| *value == f64::NEG_INFINITY));
}

#[test]
fn active_set_limits_including_zero_cannot_report_convergence() {
    let mut state = SEED;
    let problem = seeded_problem(&mut state);
    let init = phase_one_count(&problem, 0);
    let outer = active_outer_count(&problem, init, 0);
    assert_eq!(
        problem.solve_active_set(init, 0),
        Err(ActiveSetError::IterationLimitReached)
    );
    assert_eq!(
        problem.feasible_start(0),
        Err(AegisError::IterationLimitReached)
    );
    assert_eq!(
        problem.solve_active_set(0, outer),
        Err(ActiveSetError::FeasibleStart(
            AegisError::IterationLimitReached
        ))
    );
    assert_eq!(
        problem.solve_active_set(init, outer - 1),
        Err(ActiveSetError::IterationLimitReached)
    );
    problem
        .solve_active_set(init, outer)
        .unwrap_or_else(|error| fail(0, &format!("exact active-set budget {error:?}")));
}

#[test]
fn admm_limits_including_zero_cannot_report_convergence() {
    let mut state = SEED;
    let problem = seeded_problem(&mut state);
    let Some((admm_outer, _, _)) = independent_admm(&problem, ADMM_CAP) else {
        fail(0, "independent ADMM exhausted the recording cap");
    };
    let bounds = inequality_bounds(&problem);
    let initial = zero_start();
    match AdmmPrimal::default().solve(&problem, &bounds, (RHO, SIGMA), TOL, 0, initial) {
        Err(AdmmSolveError::IterationLimitReached { residuals }) => {
            assert!(!residuals.meets(TOL));
        }
        other => fail(0, &format!("zero ADMM budget {other:?}")),
    }
    match AdmmPrimal::default().solve(
        &problem,
        &bounds,
        (RHO, SIGMA),
        TOL,
        admm_outer - 1,
        initial,
    ) {
        Err(AdmmSolveError::IterationLimitReached { residuals }) => {
            assert!(!residuals.meets(TOL));
        }
        other => fail(0, &format!("short ADMM budget {other:?}")),
    }
    let solution = AdmmPrimal::default()
        .solve(&problem, &bounds, (RHO, SIGMA), TOL, admm_outer, initial)
        .unwrap_or_else(|error| fail(0, &format!("exact ADMM budget {error:?}")));
    assert_eq!(solution.iterations, admm_outer);
    assert!(solution.residuals.meets(TOL));
}
