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

#[test]
fn projects_interior_saturated_and_fixed_rows_and_preserves_unused_rows() {
    let problem = QpProblem {
        h: Mat { data: [[1.0]] },
        c: column([0.0]),
        a: Mat { data: [[0.0]; 5] },
        b: column([0.0; 5]),
        active_rows: 4,
    };
    let bounds = AdmmBounds {
        lower: column([-1.0, f64::NEG_INFINITY, 2.0, f64::MAX, f64::NAN]),
        upper: column([1.0, -1.0, f64::INFINITY, f64::MAX, f64::NAN]),
    };
    let previous = AdmmIterates {
        x: column([0.0]),
        z: column([9.0; 5]),
        u: column([0.5, 1.0, 1.0, 0.0, 7.0]),
    };
    let next = AdmmPrimal::default()
        .step_projected(&problem, &bounds, 1.0, 1.0, &previous)
        .unwrap();
    assert_eq!(next.z, column([0.5, -1.0, 2.0, f64::MAX, 9.0]));
    assert_eq!(next.u, column([0.0, 2.0, -1.0, -f64::MAX, 7.0]));
    assert_eq!(previous.z, column([9.0; 5]));
    assert_eq!(previous.u, column([0.5, 1.0, 1.0, 0.0, 7.0]));
}

#[test]
fn rejects_invalid_bounds_iterates_and_projection_overflow() {
    use aegis_linalg::AegisError;
    use aegis_qp::AdmmStepError;

    let problem = QpProblem {
        h: Mat { data: [[1.0]] },
        c: column([0.0]),
        a: Mat { data: [[0.0]] },
        b: column([0.0]),
        active_rows: 1,
    };
    let previous = AdmmIterates {
        x: column([0.0]),
        z: column([f64::MAX]),
        u: column([f64::MAX]),
    };
    let mut solver = AdmmPrimal::default();
    let mut step = |lower, upper, previous: &AdmmIterates<1, 1>| {
        let bounds = AdmmBounds {
            lower: column([lower]),
            upper: column([upper]),
        };
        solver.step_projected(&problem, &bounds, 1.0, 1.0, previous)
    };
    for (lower, upper) in [
        (1.0, 0.0),
        (f64::NAN, 0.0),
        (f64::INFINITY, f64::INFINITY),
        (f64::NEG_INFINITY, f64::NEG_INFINITY),
    ] {
        assert_eq!(
            step(lower, upper, &previous),
            Err(AdmmStepError::InvalidBounds { row: 0 })
        );
    }
    assert_eq!(
        step(-f64::MAX, -f64::MAX, &previous),
        Err(AdmmStepError::NonFiniteProjection { row: 0 })
    );
    let invalid = AdmmIterates {
        u: column([f64::INFINITY]),
        ..previous
    };
    assert_eq!(
        step(-1.0, 1.0, &invalid),
        Err(AdmmStepError::Primal(AegisError::NonFiniteInput.into()))
    );
}
