use aegis_linalg::{ColVec, Mat};
use aegis_qp::{BlockingStep, QpProblem};

const ORIGIN: ColVec<2> = Mat { data: [[0.0]; 2] };
const DIRECTION: ColVec<2> = Mat { data: [[2.0]; 2] };

fn problem() -> QpProblem<2, 6> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: ORIGIN,
        a: Mat {
            data: [
                [1.0, 0.0],
                [0.0, 1.0],
                [2.0, 0.0],
                [-1.0, 0.0],
                [1.0, -1.0],
                [1.0, 1.0],
            ],
        },
        b: Mat {
            data: [[1.5], [1.0], [2.0], [0.0], [0.0], [-1.0]],
        },
        active_rows: 5,
    }
}

#[test]
fn earliest_intersecting_bound_limits_the_step() {
    let mut qp = problem();
    qp.b.data[2] = [1.5];
    let step = qp.blocking_step(&ORIGIN, &DIRECTION).unwrap();
    assert_eq!(step.fraction, 0.375);
    assert_eq!(step.row, Some(2));
}

#[test]
fn ties_keep_the_first_approaching_row() {
    assert_eq!(
        problem().blocking_step(&ORIGIN, &DIRECTION),
        Ok(BlockingStep {
            fraction: 0.5,
            row: Some(1),
        })
    );
}

#[test]
fn distinguishes_zero_unit_and_unobstructed_steps() {
    let mut qp = problem();
    qp.active_rows = 1;
    for (bound, expected) in [
        (0.0, (0.0, Some(0))),
        (2.0, (1.0, Some(0))),
        (3.0, (1.0, None)),
    ] {
        qp.b.data[0] = [bound];
        let step = qp.blocking_step(&ORIGIN, &DIRECTION).unwrap();
        assert_eq!((step.fraction, step.row), expected);
    }
    let step = qp.blocking_step(&ORIGIN, &ORIGIN).unwrap();
    assert_eq!((step.fraction, step.row), (1.0, None));
}

#[test]
fn empty_problem_still_requires_finite_direction() {
    let mut qp = problem();
    qp.active_rows = 0;
    let step = qp.blocking_step(&ORIGIN, &DIRECTION).unwrap();
    assert_eq!((step.fraction, step.row), (1.0, None));
    let invalid = Mat {
        data: [[f64::NAN], [0.0]],
    };
    assert_eq!(
        qp.blocking_step(&ORIGIN, &invalid),
        Err(aegis_qp::BlockingStepError::NonFiniteDirection)
    );
    assert_eq!(
        qp.blocking_step(&invalid, &DIRECTION),
        Err(aegis_qp::BlockingStepError::NonFinitePrimal)
    );
}

#[test]
fn validates_later_rows_after_finding_a_zero_step() {
    use aegis_qp::BlockingStepError::{Infeasible, NonFiniteArithmetic};

    let mut qp = problem();
    qp.b.data[0] = [0.0];
    qp.b.data[1] = [-1.0];
    assert_eq!(
        qp.blocking_step(&ORIGIN, &DIRECTION),
        Err(Infeasible { row: 1 })
    );
    qp.b.data[1] = [1.0];
    qp.a.data[1] = [0.0, f64::MAX];
    assert_eq!(
        qp.blocking_step(&ORIGIN, &DIRECTION),
        Err(NonFiniteArithmetic { row: 1 })
    );
}

#[test]
fn rejects_invalid_capacity_before_indexing() {
    use aegis_linalg::AegisError::ActiveRowCapacityExceeded;
    use aegis_qp::BlockingStepError::InvalidProblem;

    let mut qp = problem();
    qp.active_rows = 7;
    assert_eq!(
        qp.blocking_step(&ORIGIN, &DIRECTION),
        Err(InvalidProblem(ActiveRowCapacityExceeded))
    );
}

#[test]
fn skips_a_distant_bound_whose_fraction_would_overflow() {
    let mut qp = problem();
    qp.active_rows = 1;
    qp.b.data[0] = [f64::MAX];
    let direction = Mat {
        data: [[0.5], [0.0]],
    };
    let step = qp.blocking_step(&ORIGIN, &direction).unwrap();
    assert_eq!((step.fraction, step.row), (1.0, None));
}
