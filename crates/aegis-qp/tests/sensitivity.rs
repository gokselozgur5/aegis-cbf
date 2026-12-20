use aegis_linalg::Mat;
use aegis_qp::QpProblem;

fn problem(bound: f64) -> QpProblem<1, 1> {
    QpProblem {
        h: Mat { data: [[2.0]] },
        c: Mat { data: [[-4.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[bound]] },
        active_rows: 1,
    }
}

fn cost(z: f64) -> f64 {
    z * z - 4.0 * z
}

fn solve(bound: f64) -> (f64, f64) {
    let solution = problem(bound).solve_active_set(0, 8).unwrap();
    assert!(solution.residuals.passes());
    (solution.primal.data[0][0], solution.multipliers.data[0][0])
}

#[test]
fn cost_slope_matches_signed_multiplier_inside_active_region() {
    let delta = 0.25;
    let (z0, lambda) = solve(1.0);
    let (z_lo, lambda_lo) = solve(1.0 - delta);
    let (z_hi, lambda_hi) = solve(1.0 + delta);
    assert!(lambda > 0.0 && lambda_lo > 0.0 && lambda_hi > 0.0);
    assert_eq!([z0, z_lo, z_hi], [1.0, 1.0 - delta, 1.0 + delta]);
    let slope = (cost(z_hi) - cost(z_lo)) / (2.0 * delta);
    assert!(
        (slope + lambda).abs() < 1e-12,
        "delta {delta}: slope {slope}, lambda {lambda}, primal {z0}"
    );
}

#[test]
fn crossing_an_active_set_boundary_breaks_the_nominal_shadow_price() {
    let (z, lambda) = solve(1.0);
    let (z_free, lambda_free) = solve(2.5);
    assert_eq!(z, 1.0);
    assert!(lambda > 0.0);
    assert_eq!(z_free, 2.0);
    assert_eq!(lambda_free, 0.0);
    let slope = (cost(z_free) - cost(z)) / (2.5 - 1.0);
    assert!(
        (slope + lambda).abs() > 0.5,
        "crossing slope {slope} matched signed multiplier {}",
        -lambda
    );
}
