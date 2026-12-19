use aegis_linalg::{ColVec, Mat};
use aegis_qp::{AdmmBounds, AdmmIterates, AdmmPrimal, QpProblem};

fn column<const N: usize>(entries: [f64; N]) -> ColVec<N> {
    Mat {
        data: entries.map(|value| [value]),
    }
}

#[test]
fn projected_steps_match_an_independent_scalar_recurrence() {
    let problem = QpProblem {
        h: Mat { data: [[2.0]] },
        c: column([-3.0]),
        a: Mat { data: [[2.0]] },
        b: column([1.0]),
        active_rows: 1,
    };
    let bounds = AdmmBounds {
        lower: column([f64::NEG_INFINITY]),
        upper: problem.b,
    };
    let mut solver = AdmmPrimal::default();
    let (rho, sigma) = (3.0, 0.5);
    let (mut x, mut z, mut u) = (0.5, 1.0, -0.25);
    let mut previous = AdmmIterates {
        x: column([x]),
        z: column([z]),
        u: column([u]),
    };
    for _ in 0..4 {
        let next = solver
            .step_projected(&problem, &bounds, rho, sigma, &previous)
            .unwrap();
        x = (0.5 * x + 3.0 + 6.0 * z - 6.0 * u) / 14.5;
        let candidate = 2.0 * x + u;
        z = if candidate > 1.0 { 1.0 } else { candidate };
        u += 2.0 * x - z;
        for (actual, expected) in [(next.x, x), (next.z, z), (next.u, u)] {
            assert!((actual.data[0][0] - expected).abs() < 1e-12);
        }
        previous = next;
    }
}
