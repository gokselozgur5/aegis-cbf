//! Replay a versioned numerical corpus and compare typed outcome categories.

use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem, EvaluationError};
use aegis_cbf::alpha::{BarrierGain, GainError};
use aegis_cbf::fallback::{BrakingFilter, FallbackReason, FilterOutcome};
use aegis_cbf::lie::{first_order_row, LieError};
use aegis_cbf::poles::{expand_poles, PoleError};
use aegis_cbf::slack::{LyapunovRow, QpCoefficients, SlackError};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;
use std::panic::{catch_unwind, AssertUnwindSafe};

const CORPUS_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Ok,
    NonFiniteInput,
    InvalidCoefficient,
    UnrepresentableResult,
    NonFiniteState,
    NoControlAuthority,
    PrimalInfeasible,
    IterationLimit,
    RowCapacityExceeded,
    NonFinitePole,
    UnstablePole,
    InsufficientCapacity,
    InvalidWeight,
    PenaltyOverflow,
}

fn gain_category(result: Result<f64, GainError>) -> Category {
    match result {
        Ok(_) => Category::Ok,
        Err(GainError::InvalidCoefficient) => Category::InvalidCoefficient,
        Err(GainError::NonFiniteInput) => Category::NonFiniteInput,
        Err(GainError::UnrepresentableResult) => Category::UnrepresentableResult,
    }
}

fn first_divergence(observed: &[Category], expected: &[Category]) -> Option<usize> {
    let limit = observed.len().min(expected.len());
    for index in 0..limit {
        if observed[index] != expected[index] {
            return Some(index);
        }
    }
    if observed.len() == expected.len() {
        None
    } else {
        Some(limit)
    }
}

#[test]
fn comparator_accepts_matching_fixture_and_reports_first_control_divergence() {
    let fixture = [Category::Ok, Category::NonFiniteInput];
    assert_eq!(first_divergence(&fixture, &fixture), None);

    let control = [Category::Ok, Category::Ok];
    assert_eq!(first_divergence(&control, &fixture), Some(1));
    assert_eq!(CORPUS_VERSION, 1);
}

const GAIN_CASES: [(&str, Category); 6] = [
    ("gain-linear-finite", Category::Ok),
    ("gain-linear-subnormal", Category::UnrepresentableResult),
    ("gain-linear-nan", Category::NonFiniteInput),
    ("gain-linear-inf", Category::NonFiniteInput),
    ("gain-invalid-coefficient", Category::InvalidCoefficient),
    ("gain-cubic-overflow", Category::UnrepresentableResult),
];

fn replay_gain(id: &str) -> Category {
    let linear = BarrierGain::linear(0.5).expect("documented finite coefficient");
    match id {
        "gain-linear-finite" => gain_category(linear.evaluate(2.0)),
        "gain-linear-subnormal" => gain_category(linear.evaluate(-f64::from_bits(1))),
        "gain-linear-nan" => gain_category(linear.evaluate(f64::NAN)),
        "gain-linear-inf" => gain_category(linear.evaluate(f64::INFINITY)),
        "gain-invalid-coefficient" => match BarrierGain::linear(0.0) {
            Ok(_) => Category::Ok,
            Err(error) => gain_category(Err(error)),
        },
        "gain-cubic-overflow" => gain_category(BarrierGain::cubic(f64::MAX).unwrap().evaluate(2.0)),
        other => panic!("unknown corpus id {other}"),
    }
}

fn replay_corpus(cases: &[(&str, Category)], replay: fn(&str) -> Category) {
    let mut observed = [Category::Ok; 16];
    assert!(cases.len() <= observed.len());
    for (index, (id, _)) in cases.iter().enumerate() {
        observed[index] = catch_unwind(AssertUnwindSafe(|| replay(id)))
            .unwrap_or_else(|_| panic!("corpus v{CORPUS_VERSION} unwound at {id}"));
    }
    let expected: [Category; 16] = {
        let mut values = [Category::Ok; 16];
        for (index, (_, category)) in cases.iter().enumerate() {
            values[index] = *category;
        }
        values
    };
    if let Some(index) = first_divergence(&observed[..cases.len()], &expected[..cases.len()]) {
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "optimized"
        };
        panic!(
            "corpus v{CORPUS_VERSION} {profile} first divergent input: {}",
            cases[index].0
        );
    }
}

#[test]
fn replays_gain_corpus_without_unwind() {
    replay_corpus(&GAIN_CASES, replay_gain);
}

struct Scalar {
    drift: f64,
    control: f64,
}

impl ControlAffineSystem<1, 1> for Scalar {
    fn drift(&self, _: &ColVec<1>) -> ColVec<1> {
        Mat {
            data: [[self.drift]],
        }
    }
    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 1> {
        Mat {
            data: [[self.control]],
        }
    }
}

impl BarrierConstraint<1> for Scalar {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        (state.data[0][0], Mat { data: [[1.0]] })
    }
}

const LIE_CASES: [(&str, Category); 3] = [
    ("lie-finite-row", Category::Ok),
    ("lie-zero-authority", Category::NoControlAuthority),
    ("lie-nan-state", Category::NonFiniteState),
];

fn lie_category(result: Result<Option<aegis_cbf::lie::BarrierRow<1>>, LieError>) -> Category {
    match result {
        Ok(_) => Category::Ok,
        Err(LieError::Evaluation(EvaluationError::NonFiniteState)) => Category::NonFiniteState,
        Err(LieError::NoControlAuthority) => Category::NoControlAuthority,
        Err(_) => Category::NonFiniteInput,
    }
}

fn replay_lie(id: &str) -> Category {
    let finite = Scalar {
        drift: -7.0,
        control: 2.0,
    };
    match id {
        "lie-finite-row" => {
            match first_order_row(&finite, &finite, &Mat { data: [[1.0]] }, |h| 3.0 * h) {
                Ok(_) => Category::Ok,
                Err(_) => Category::NonFiniteInput,
            }
        }
        "lie-zero-authority" => {
            let model = Scalar {
                drift: -2.0,
                control: 0.0,
            };
            lie_category(first_order_row(
                &model,
                &model,
                &Mat { data: [[1.0]] },
                |h| h,
            ))
        }
        "lie-nan-state" => lie_category(first_order_row(
            &finite,
            &finite,
            &Mat { data: [[f64::NAN]] },
            |h| h,
        )),
        other => panic!("unknown corpus id {other}"),
    }
}

#[test]
fn replays_lie_corpus_without_unwind() {
    replay_corpus(&LIE_CASES, replay_lie);
}

fn vector<const N: usize>(values: [f64; N]) -> ColVec<N> {
    Mat {
        data: values.map(|value| [value]),
    }
}

fn braking_filter() -> BrakingFilter<2> {
    BrakingFilter::new(
        vector([-1.0, -3.0]),
        vector([2.0, 0.5]),
        vector([-0.75, 0.25]),
    )
    .unwrap()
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

fn filter_category(outcome: FilterOutcome<2>) -> Category {
    match outcome {
        FilterOutcome::Optimal(_) => Category::Ok,
        FilterOutcome::FallbackBraking {
            reason: FallbackReason::NonFiniteInput,
            ..
        } => Category::NonFiniteInput,
        FilterOutcome::FallbackBraking {
            reason: FallbackReason::PrimalInfeasible,
            ..
        } => Category::PrimalInfeasible,
        FilterOutcome::FallbackBraking {
            reason: FallbackReason::IterationLimit,
            ..
        } => Category::IterationLimit,
        FilterOutcome::FallbackBraking {
            reason: FallbackReason::RowCapacityExceeded,
            ..
        } => Category::RowCapacityExceeded,
        FilterOutcome::FallbackBraking { reason, .. } => panic!("unexpected fallback {reason:?}"),
    }
}

const FILTER_CASES: [(&str, Category); 5] = [
    ("filter-optimal", Category::Ok),
    ("filter-nan-state", Category::NonFiniteInput),
    ("filter-infeasible", Category::PrimalInfeasible),
    ("filter-iteration-limit", Category::IterationLimit),
    ("filter-row-capacity", Category::RowCapacityExceeded),
];

fn replay_filter(id: &str) -> Category {
    let filter = braking_filter();
    match id {
        "filter-optimal" => filter_category(filter.filter(&vector([0.0]), toy_problem(), 8, 16)),
        "filter-nan-state" => {
            filter_category(filter.filter(&vector([f64::NAN]), toy_problem(), 8, 16))
        }
        "filter-infeasible" => {
            let mut problem = toy_problem();
            problem.active_rows = 1;
            problem.a.data[0] = [-1.0, 0.0];
            problem.b.data[0] = [-3.0];
            filter_category(filter.filter(&vector([0.0]), problem, 8, 16))
        }
        "filter-iteration-limit" => {
            filter_category(filter.filter(&vector([0.0]), toy_problem(), 8, 1))
        }
        "filter-row-capacity" => {
            let mut problem = toy_problem();
            problem.active_rows = usize::MAX;
            filter_category(filter.filter(&vector([0.0]), problem, 8, 16))
        }
        other => panic!("unknown corpus id {other}"),
    }
}

#[test]
fn replays_filter_corpus_without_unwind() {
    replay_corpus(&FILTER_CASES, replay_filter);
}

fn pole_category(result: Result<usize, PoleError>) -> Category {
    match result {
        Ok(_) => Category::Ok,
        Err(PoleError::NonFinitePole) => Category::NonFinitePole,
        Err(PoleError::UnstablePole) => Category::UnstablePole,
        Err(PoleError::InsufficientCapacity) => Category::InsufficientCapacity,
        Err(_) => Category::UnrepresentableResult,
    }
}

const POLE_CASES: [(&str, Category); 4] = [
    ("poles-finite", Category::Ok),
    ("poles-nan", Category::NonFinitePole),
    ("poles-zero", Category::UnstablePole),
    ("poles-capacity", Category::InsufficientCapacity),
];

fn replay_poles(id: &str) -> Category {
    let mut coefficients = [0.0; 3];
    match id {
        "poles-finite" => pole_category(expand_poles(&[-2.0, -3.0], &mut coefficients)),
        "poles-nan" => pole_category(expand_poles(&[f64::NAN], &mut coefficients)),
        "poles-zero" => pole_category(expand_poles(&[0.0], &mut coefficients)),
        "poles-capacity" => pole_category(expand_poles(&[-1.0, -2.0, -3.0], &mut coefficients)),
        other => panic!("unknown corpus id {other}"),
    }
}

#[test]
fn replays_pole_corpus_without_unwind() {
    replay_corpus(&POLE_CASES, replay_poles);
}

const HARD: QpCoefficients<1, 3> = QpCoefficients {
    h: Mat { data: [[2.0]] },
    c: Mat { data: [[0.0]] },
    a: Mat {
        data: [[1.0], [-1.0], [9.0]],
    },
    b: Mat {
        data: [[0.0], [2.0], [-9.0]],
    },
    active_rows: 2,
};

const TRACKING: LyapunovRow<1> = LyapunovRow {
    a: Mat { data: [[-1.0]] },
    b: -1.0,
};

fn slack_category(result: Result<QpCoefficients<2, 5>, SlackError>) -> Category {
    match result {
        Ok(_) => Category::Ok,
        Err(SlackError::InvalidWeight) => Category::InvalidWeight,
        Err(SlackError::PenaltyOverflow) => Category::PenaltyOverflow,
        Err(SlackError::NonFiniteInput) => Category::NonFiniteInput,
        Err(_) => Category::UnrepresentableResult,
    }
}

const SLACK_CASES: [(&str, Category); 4] = [
    ("slack-finite", Category::Ok),
    ("slack-zero-weight", Category::InvalidWeight),
    ("slack-nan-tracking", Category::NonFiniteInput),
    ("slack-overflow-weight", Category::PenaltyOverflow),
];

fn replay_slack(id: &str) -> Category {
    match id {
        "slack-finite" => slack_category(HARD.with_lyapunov_slack::<2, 5>(TRACKING, 3.0)),
        "slack-zero-weight" => slack_category(HARD.with_lyapunov_slack::<2, 5>(TRACKING, 0.0)),
        "slack-nan-tracking" => slack_category(HARD.with_lyapunov_slack::<2, 5>(
            LyapunovRow {
                b: f64::NAN,
                ..TRACKING
            },
            3.0,
        )),
        "slack-overflow-weight" => {
            slack_category(HARD.with_lyapunov_slack::<2, 5>(TRACKING, f64::MAX))
        }
        other => panic!("unknown corpus id {other}"),
    }
}

#[test]
fn replays_slack_corpus_without_unwind() {
    replay_corpus(&SLACK_CASES, replay_slack);
}
