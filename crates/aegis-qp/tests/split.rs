use aegis_linalg::{AegisError, Mat};
use aegis_qp::{AdmmError, QpProblem};

#[test]
fn rejects_asymmetry_before_rounding_the_primal_matrix() {
    let scale = (1_u64 << 54) as f64;
    let problem = QpProblem {
        h: Mat {
            data: [[scale, 1.0], [0.0, scale]],
        },
        c: Mat { data: [[0.0]; 2] },
        a: Mat { data: [[1.0, 1.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    };
    assert_eq!(
        problem.factor_admm_primal(scale, 1.0),
        Err(AdmmError::LinearAlgebra(AegisError::NotPositiveDefinite))
    );
}

#[test]
fn primal_step_matches_dense_elimination_for_a_bounded_quadratic() {
    let problem = QpProblem {
        h: Mat {
            data: [[4.0, 1.0], [1.0, 3.0]],
        },
        c: Mat {
            data: [[1.0], [-2.0]],
        },
        a: Mat {
            data: [[1.0, 2.0], [-1.0, 1.0], [0.0, -1.0], [50.0, 50.0]],
        },
        b: Mat { data: [[2.0]; 4] },
        active_rows: 3,
    };
    let actual = aegis_qp::AdmmPrimal::default()
        .step(
            &problem,
            2.0,
            0.5,
            &Mat {
                data: [[2.0], [-2.0]],
            },
            &Mat {
                data: [[1.0], [-1.0], [0.0], [10.0]],
            },
            &Mat {
                data: [[0.5], [1.0], [0.0], [20.0]],
            },
        )
        .unwrap();
    // Eliminate the first variable from the expanded dense system.
    let second = (1.0 - 3.0 * 4.5 / 8.5) / (15.5 - 3.0 * 3.0 / 8.5);
    let first = (4.5 - 3.0 * second) / 8.5;
    assert!((actual.data[0][0] - first).abs() < 1e-12);
    assert!((actual.data[1][0] - second).abs() < 1e-12);
}

fn scalar_problem() -> QpProblem<1, 1> {
    QpProblem {
        h: Mat { data: [[2.0]] },
        c: Mat { data: [[0.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    }
}

#[test]
fn factor_refreshes_for_coefficients_row_count_and_each_penalty() {
    let mut problem = scalar_problem();
    let mut cache = aegis_qp::AdmmPrimal::default();
    let mut pivot = |problem: &QpProblem<1, 1>, rho, sigma| {
        cache.factor(problem, rho, sigma).unwrap().diagonal().data[0][0]
    };
    assert_eq!(pivot(&problem, 1.0, 1.0), 4.0);
    problem.h.data[0][0] = 3.0;
    assert_eq!(pivot(&problem, 1.0, 1.0), 5.0);
    problem.a.data[0][0] = 2.0;
    assert_eq!(pivot(&problem, 1.0, 1.0), 8.0);
    assert_eq!(pivot(&problem, 2.0, 1.0), 12.0);
    assert_eq!(pivot(&problem, 2.0, 2.0), 13.0);
    problem.active_rows = 0;
    assert_eq!(pivot(&problem, 2.0, 2.0), 5.0);
}

#[test]
fn rejects_invalid_penalties_and_recovers_after_singular_refactor() {
    let mut cache = aegis_qp::AdmmPrimal::default();
    let mut problem = scalar_problem();
    let original = *cache.factor(&problem, 1.0, 1.0).unwrap();
    for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            cache.factor(&problem, invalid, 1.0),
            Err(AdmmError::InvalidPenalty)
        );
        assert_eq!(
            cache.factor(&problem, 1.0, invalid),
            Err(AdmmError::InvalidPenalty)
        );
    }

    problem.h.data[0][0] = -2.0;
    assert_eq!(
        cache.factor(&problem, 1.0, 1.0),
        Err(AdmmError::LinearAlgebra(AegisError::NotPositiveDefinite))
    );
    assert_eq!(cache.factor(&scalar_problem(), 1.0, 1.0), Ok(&original));
    assert_eq!(
        cache.factor(&problem, 1.0, 2.0).unwrap().diagonal().data,
        [[1.0]]
    );
}

#[test]
fn rejects_non_finite_data_and_arithmetic() {
    let mut cache = aegis_qp::AdmmPrimal::default();
    let mut problem = scalar_problem();
    let zero = Mat { data: [[0.0]] };
    let invalid = Mat { data: [[f64::NAN]] };
    let huge = Mat { data: [[f64::MAX]] };
    let expected = Err(AdmmError::LinearAlgebra(AegisError::NonFiniteInput));
    for (x, z, y) in [
        (&invalid, &zero, &zero),
        (&zero, &invalid, &zero),
        (&zero, &zero, &invalid),
    ] {
        assert_eq!(cache.step(&problem, 1.0, 1.0, x, z, y), expected);
    }
    assert_eq!(
        cache.step(&problem, 2.0, 1.0, &zero, &huge, &zero),
        expected
    );
    assert_eq!(
        cache.step(&problem, 1.0, 2.0, &huge, &zero, &zero),
        expected
    );

    cache.factor(&problem, 1.0, 1.0).unwrap();
    problem.c = invalid;
    assert_eq!(
        cache.factor(&problem, 1.0, 1.0),
        Err(AdmmError::LinearAlgebra(AegisError::NonFiniteInput))
    );
    problem.c = zero;
    problem.active_rows = 2;
    assert_eq!(
        cache.factor(&problem, 1.0, 1.0),
        Err(AdmmError::LinearAlgebra(
            AegisError::ActiveRowCapacityExceeded
        ))
    );
}
