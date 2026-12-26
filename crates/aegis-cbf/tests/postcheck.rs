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

fn failed(reason: PostCheckReason) -> PostCheck<2> {
    let command = ColVec { data: [[-1.0]; 2] };
    PostCheck::Failed { command, reason }
}

// Rows `u0 + u1 <= 1`, `u0 <= 0` and `u1 <= 0`, with failure action -1.
fn pair(command: [f64; 2], b: [f64; 3], active_rows: usize) -> PostCheck<2> {
    let command = ColVec {
        data: command.map(|u| [u]),
    };
    let a = Mat {
        data: [[1.0, 1.0], [1.0, 0.0], [0.0, 1.0]],
    };
    let b = ColVec {
        data: b.map(|v| [v]),
    };
    recheck(command, &a, &b, active_rows, ColVec { data: [[-1.0]; 2] })
}

#[test]
fn first_violated_row_is_named() {
    let reason = PostCheckReason::HardRowViolated { row: 1 };
    assert_eq!(pair([0.5, 0.5], [1.0, 0.0, 0.0], 3), failed(reason));
}

#[test]
fn rows_past_the_active_prefix_are_not_read() {
    let command = ColVec {
        data: [[0.5], [0.5]],
    };
    let result = pair([0.5, 0.5], [1.0, f64::NAN, 0.0], 1);
    assert_eq!(result, PostCheck::Accepted(command));
}

#[test]
fn nonfinite_command_has_its_own_reason() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let result = pair([0.0, value], [1.0; 3], 0);
        assert_eq!(result, failed(PostCheckReason::NonFiniteCommand));
    }
}

#[test]
fn row_count_above_capacity_has_its_own_reason() {
    let result = pair([0.0; 2], [1.0; 3], 4);
    assert_eq!(result, failed(PostCheckReason::RowCapacityExceeded));
}

#[test]
fn nonfinite_bound_does_not_hold() {
    let reason = PostCheckReason::HardRowViolated { row: 0 };
    let result = pair([0.0; 2], [f64::INFINITY, 1.0, 1.0], 3);
    assert_eq!(result, failed(reason));
}
