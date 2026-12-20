//! Replay a versioned numerical corpus and compare typed outcome categories.

use aegis_cbf::alpha::{BarrierGain, GainError};
use std::panic::{catch_unwind, AssertUnwindSafe};

const CORPUS_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Ok,
    NonFiniteInput,
    InvalidCoefficient,
    UnrepresentableResult,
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
        panic!(
            "corpus v{CORPUS_VERSION} first divergent input: {}",
            cases[index].0
        );
    }
}

#[test]
fn replays_gain_corpus_without_unwind() {
    replay_corpus(&GAIN_CASES, replay_gain);
}
