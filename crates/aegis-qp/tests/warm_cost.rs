//! Cold against warm ADMM iteration counts on a slowly changing problem:
//! minimise `0.5 x^2 - t x` subject to `x <= 1`, so `x = min(t, 1)`.

use aegis_linalg::Mat;
use aegis_qp::{AdmmBounds, AdmmIterates, AdmmPrimal, AdmmSolution, QpProblem};

const SWEEP: [f64; 5] = [0.90, 0.95, 1.00, 1.05, 1.10];

fn col(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn solve(t: f64, initial: AdmmIterates<1, 1>) -> AdmmSolution<1, 1> {
    let problem = QpProblem {
        h: col(1.0),
        c: col(-t),
        a: col(1.0),
        b: col(1.0),
        active_rows: 1,
    };
    let bounds = AdmmBounds {
        lower: col(f64::NEG_INFINITY),
        upper: problem.b,
    };
    let solution = AdmmPrimal::default()
        .solve(&problem, &bounds, (1.0, 1e-6), 1e-9, 1_000, initial)
        .expect("bounded solve converges");
    // The scaled dual times rho = 1 is the multiplier.
    let certificate = problem.kkt_residuals(&solution.iterates.x, &solution.iterates.u);
    assert!(certificate.expect("finite certificate").passes(), "t = {t}");
    solution
}

fn warm(t: f64, previous: Option<AdmmSolution<1, 1>>) -> AdmmSolution<1, 1> {
    solve(t, previous.map_or_else(zero, |solution| solution.iterates))
}

fn zero() -> AdmmIterates<1, 1> {
    AdmmIterates {
        x: col(0.0),
        z: col(0.0),
        u: col(0.0),
    }
}

#[test]
fn cold_and_warm_reach_the_analytical_solution() {
    let mut previous = None;
    let mut was_active = false;
    let (mut changed, mut unchanged) = (Vec::new(), Vec::new());
    println!(
        "{} {}, debug assertions {}, N = 1, M = 1, {} steps, tolerance 1e-9",
        std::env::consts::ARCH,
        std::env::consts::OS,
        cfg!(debug_assertions),
        SWEEP.len()
    );
    for t in SWEEP {
        let cold = solve(t, zero());
        let hot = warm(t, previous);
        for (label, solution) in [("cold", cold), ("warm", hot)] {
            let x = solution.iterates.x.data[0][0];
            assert!((x - t.min(1.0)).abs() <= 1e-7, "{label} t = {t}: x = {x}");
        }
        previous = Some(hot);

        let active = 1.0 - hot.iterates.x.data[0][0] <= 1e-7;
        let record = (t, cold.iterations, hot.iterations);
        if active == was_active {
            unchanged.push(record);
        } else {
            changed.push(record);
        }
        was_active = active;
    }
    println!("unchanged active set (t, cold, warm): {unchanged:?}");
    println!("changed active set (t, cold, warm): {changed:?}");
    let steps = |records: &[(f64, usize, usize)]| records.iter().map(|r| r.0).collect::<Vec<_>>();
    assert_eq!(steps(&changed), [1.00]);
    assert_eq!(steps(&unchanged), [0.90, 0.95, 1.05, 1.10]);
}

#[test]
fn restarting_from_a_converged_result_takes_one_iteration() {
    for t in SWEEP {
        let cold = solve(t, zero());
        let restarted = solve(t, cold.iterates);
        assert_eq!(restarted.iterations, 1, "t = {t}, cold {}", cold.iterations);
    }
}
