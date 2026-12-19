use aegis_linalg::{AegisError, ColVec, Mat};
use aegis_qp::{DirectionError, QpProblem, WarmStartError};

const PRIMAL: ColVec<3> = Mat {
    data: [[1.0], [0.0], [0.0]],
};

fn problem() -> QpProblem<3, 3> {
    QpProblem {
        h: Mat {
            data: [[4.0, 1.0, 0.0], [1.0, 3.0, 0.0], [0.0, 0.0, 2.0]],
        },
        c: Mat {
            data: [[-3.0], [1.0], [-4.0]],
        },
        a: Mat {
            data: [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 1.0, 0.0]],
        },
        b: Mat {
            data: [[0.0], [10.0], [1.0]],
        },
        active_rows: 3,
    }
}

fn assert_vector(actual: ColVec<3>, expected: [f64; 3]) {
    for ([value], reference) in actual.data.into_iter().zip(expected) {
        assert!((value - reference).abs() < 1e-12, "{value} vs {reference}");
    }
}

#[test]
fn one_active_plane_matches_kkt_solution() {
    // Substituting y = -x into stationarity gives 5x = 1 and 2z = 4.
    let qp = problem();
    let result = qp.search_direction(&PRIMAL, &[2], 0.0, 1e-12).unwrap();
    assert_vector(result.step, [0.2, -0.2, 2.0]);
    assert_vector(result.multipliers, [0.0, 0.0, -1.6]);
}

#[test]
fn two_active_planes_match_kkt_solution() {
    // Substituting (x, -x, x) into stationarity gives 7x = 5.
    let qp = problem();
    let result = qp.search_direction(&PRIMAL, &[2, 0], 0.0, 1e-12).unwrap();
    let x = 5.0 / 7.0;
    assert_vector(result.step, [x, -x, x]);
    assert_vector(result.multipliers, [4.0 - 2.0 * x, 0.0, -1.0 - 3.0 * x]);
}

#[test]
fn empty_working_set_matches_unconstrained_direction() {
    let qp = problem();
    let result = qp.search_direction(&PRIMAL, &[], 0.0, 1e-12).unwrap();
    assert_vector(result.step, [-1.0 / 11.0, -7.0 / 11.0, 2.0]);
    assert_vector(result.multipliers, [0.0; 3]);
}

#[test]
fn rejects_invalid_working_sets_and_dimensions() {
    let mut qp = problem();
    qp.a.data[0] = [2.0, 2.0, 0.0];
    qp.b.data[0] = [2.0];
    for (active, error) in [
        (&[2, 0][..], WarmStartError::DependentRow { row: 0 }),
        (&[2, 2][..], WarmStartError::DuplicateRow { row: 2 }),
        (&[3][..], WarmStartError::RowOutOfRange { row: 3 }),
        (&[0, 1, 2, 3][..], WarmStartError::TooManyActiveRows),
    ] {
        assert_eq!(
            qp.search_direction(&PRIMAL, active, 0.0, 1e-12),
            Err(DirectionError::InvalidWarmStart(error))
        );
    }
    qp.active_rows = 4;
    assert_eq!(
        qp.search_direction(&PRIMAL, &[], 0.0, 1e-12),
        Err(DirectionError::InvalidWarmStart(
            WarmStartError::InvalidProblem(AegisError::ActiveRowCapacityExceeded)
        ))
    );
}

#[test]
fn rejects_nonpositive_hessian() {
    let mut qp = problem();
    qp.h.data[0][0] = -1.0;
    assert_eq!(
        qp.search_direction(&PRIMAL, &[], 0.0, 1e-12),
        Err(DirectionError::Hessian(AegisError::NotPositiveDefinite))
    );
}

#[test]
fn rejects_a_schur_pivot_lost_to_underflow() {
    let mut qp = problem();
    qp.a.data[2] = [1e-200, 0.0, 0.0];
    qp.b.data[2] = [1e-200];
    assert_eq!(
        qp.search_direction(&PRIMAL, &[2], 0.0, 1e-12),
        Err(DirectionError::SchurComplement(
            AegisError::NotPositiveDefinite
        ))
    );
}

#[test]
fn rejects_a_nonfinite_objective_gradient_from_finite_data() {
    let mut qp = problem();
    qp.h.data = [[f64::MAX, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    qp.c.data[0] = [f64::MAX];
    assert_eq!(
        qp.search_direction(&PRIMAL, &[], 0.0, 1e-12),
        Err(DirectionError::Solve(AegisError::NonFiniteInput))
    );
}
