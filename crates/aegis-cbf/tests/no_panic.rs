//! Replay a versioned numerical corpus and compare typed outcome categories.

const CORPUS_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Ok,
    NonFiniteInput,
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
