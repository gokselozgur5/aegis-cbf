use aegis_cbf::fallback::{BrakingFilter, FallbackReason, FilterOutcome};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

fn vector<const N: usize>(values: [f64; N]) -> ColVec<N> {
    Mat {
        data: values.map(|value| [value]),
    }
}

const BRAKING: ColVec<2> = Mat {
    data: [[-0.75], [0.25]],
};

fn filter() -> BrakingFilter<2> {
    BrakingFilter::new(vector([-1.0, -3.0]), vector([2.0, 0.5]), BRAKING).unwrap()
}

fn toy_problem() -> QpProblem<2, 6> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: vector([4.0, -4.0]),
        a: Mat {
            data: [[0.0; 2]; 6],
        },
        b: vector([0.0; 6]),
        active_rows: 0,
    }
}

fn assert_bounded_optimum(outcome: FilterOutcome<2>) {
    let FilterOutcome::Optimal(control) = outcome else {
        panic!("expected a checked optimum, got {outcome:?}");
    };
    let [[first], [second]] = control.data;
    assert!((-1.0..=-1.0 + 1e-7).contains(&first));
    assert!((0.5 - 1e-7..=0.5).contains(&second));
}

#[test]
fn solves_with_asymmetric_actuator_limits() {
    assert_bounded_optimum(filter().filter(&vector([0.0]), toy_problem(), 8, 16));
}

#[test]
fn selects_exact_braking_and_recovers_after_each_failure() {
    let filter = filter();
    let state = vector([0.0]);
    let problem = toy_problem();
    let mut infeasible = problem;
    infeasible.active_rows = 1;
    infeasible.a.data[0] = [-1.0, 0.0];
    infeasible.b.data[0] = [-3.0];

    let mut needs_projection = problem;
    needs_projection.active_rows = 1;
    needs_projection.a.data[0] = [1.0, 0.0];
    needs_projection.b.data[0] = [-0.25];

    assert_bounded_optimum(filter.filter(&state, problem, 8, 16));
    for (state, qp, phase_one, search, reason) in [
        (state, infeasible, 8, 16, FallbackReason::PrimalInfeasible),
        (
            state,
            needs_projection,
            0,
            16,
            FallbackReason::FeasibleStartLimit,
        ),
        (state, problem, 8, 1, FallbackReason::IterationLimit),
        (
            vector([f64::NAN]),
            problem,
            8,
            16,
            FallbackReason::NonFiniteInput,
        ),
    ] {
        assert_eq!(
            filter.filter(&state, qp, phase_one, search),
            FilterOutcome::FallbackBraking {
                control: BRAKING,
                reason,
            }
        );
        assert_bounded_optimum(filter.filter(&vector([0.0]), problem, 8, 16));
    }
}

#[test]
fn rejects_invalid_configuration_before_solving() {
    use aegis_cbf::fallback::BrakingConfigError::*;

    let lower = vector([-1.0, -3.0]);
    let upper = vector([2.0, 0.5]);
    for (lower, upper, braking, error) in [
        (
            vector([f64::NEG_INFINITY, -3.0]),
            upper,
            BRAKING,
            NonFinite { channel: 0 },
        ),
        (
            lower,
            vector([2.0, f64::INFINITY]),
            BRAKING,
            NonFinite { channel: 1 },
        ),
        (
            lower,
            upper,
            vector([-0.75, f64::NAN]),
            NonFinite { channel: 1 },
        ),
        (
            lower,
            vector([2.0, -4.0]),
            BRAKING,
            ReversedBounds { channel: 1 },
        ),
        (
            lower,
            upper,
            vector([-1.25, 0.25]),
            BrakingOutOfBounds { channel: 0 },
        ),
        (
            lower,
            upper,
            vector([-0.75, 0.75]),
            BrakingOutOfBounds { channel: 1 },
        ),
    ] {
        assert_eq!(BrakingFilter::new(lower, upper, braking), Err(error));
    }
    assert!(BrakingFilter::new(lower, upper, vector([-1.0, 0.5])).is_ok());
}

#[test]
fn recovers_from_invalid_qp_and_preserves_solver_error() {
    use aegis_linalg::AegisError;
    use aegis_qp::{ActiveSetError, DirectionError};

    let filter = filter();
    let state = vector([0.0]);
    let problem = toy_problem();
    let mut oversized = problem;
    oversized.active_rows = usize::MAX;
    let mut no_room = problem;
    no_room.active_rows = 3;
    let mut nonfinite = problem;
    nonfinite.c.data[1] = [f64::INFINITY];
    let mut indefinite = problem;
    indefinite.h.data[0][0] = -1.0;
    let factorization_error =
        ActiveSetError::Direction(DirectionError::Hessian(AegisError::NotPositiveDefinite));

    assert_bounded_optimum(filter.filter(&state, problem, 8, 16));
    for (qp, reason) in [
        (oversized, FallbackReason::RowCapacityExceeded),
        (no_room, FallbackReason::RowCapacityExceeded),
        (nonfinite, FallbackReason::NonFiniteInput),
        (indefinite, FallbackReason::SolveFailed(factorization_error)),
    ] {
        assert_eq!(
            filter.filter(&state, qp, 8, 16),
            FilterOutcome::FallbackBraking {
                control: BRAKING,
                reason,
            }
        );
        assert_bounded_optimum(filter.filter(&state, problem, 8, 16));
    }
}

#[test]
fn fixed_channel_is_feasible_but_can_exhaust_strict_start_search() {
    let filter =
        BrakingFilter::new(vector([0.0, -3.0]), vector([0.0, 0.5]), vector([0.0, 0.25])).unwrap();
    assert_eq!(
        filter.filter(&vector([0.0]), toy_problem(), 2, 16),
        FilterOutcome::FallbackBraking {
            control: vector([0.0, 0.25]),
            reason: FallbackReason::FeasibleStartLimit,
        }
    );
}

#[test]
fn reports_an_impossible_constant_row_as_primal_infeasible() {
    let problem: QpProblem<2, 7> = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: vector([0.0, 0.0]),
        a: Mat {
            data: core::array::from_fn(|row| [if row == 1 { 1.0 } else { 0.0 }, 0.0]),
        },
        b: vector([1.0, 2.0, -1.0, 0.0, 0.0, 0.0, 0.0]),
        active_rows: 3,
    };
    assert_eq!(
        filter().filter(&vector([0.0]), problem, 8, 16),
        FilterOutcome::FallbackBraking {
            control: BRAKING,
            reason: FallbackReason::PrimalInfeasible,
        }
    );
}
