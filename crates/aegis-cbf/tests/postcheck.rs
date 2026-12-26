use aegis_cbf::postcheck::{recheck, PostCheck, PostCheckReason};
use aegis_linalg::{ColVec, Mat};

const STEP: f64 = 1.0 / 16.0;

fn scalar(value: f64) -> ColVec<1> {
    ColVec { data: [[value]] }
}

// Converts to the output step, then rechecks against the row `u <= bound`.
fn send(solved: f64, bound: f64) -> PostCheck<1> {
    let command = scalar((solved / STEP).round() * STEP);
    let a = Mat { data: [[1.0]] };
    recheck(command, &a, &scalar(bound), 1, scalar(0.0))
}

#[test]
fn rounding_across_the_bound_returns_the_failure_action() {
    let expected = PostCheck::Failed {
        command: scalar(0.0),
        reason: PostCheckReason::HardRowViolated { row: 0 },
    };
    assert_eq!(send(0.29, 0.3), expected);
}

#[test]
fn rounding_inside_the_bound_is_accepted_unchanged() {
    assert_eq!(send(0.27, 0.3), PostCheck::Accepted(scalar(0.25)));
}

#[test]
fn command_on_the_bound_is_accepted() {
    assert_eq!(send(0.29, 0.3125), PostCheck::Accepted(scalar(0.3125)));
}
