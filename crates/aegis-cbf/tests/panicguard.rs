//! Numerical and capacity boundaries of the public shield interface.

use aegis_cbf::fallback::{BrakingFilter, FallbackReason, FilterOutcome};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

const BRAKING: [[f64; 1]; 2] = [[0.0], [0.0]];

fn filter(limit: f64) -> BrakingFilter<2> {
    let vector = |v: f64| Mat { data: [[v]; 2] };
    BrakingFilter::new(vector(-limit), vector(limit), Mat { data: BRAKING }).unwrap()
}

/// Two hard rows fill the storage left by the four actuator rows.
fn problem() -> QpProblem<2, 6> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-4.0], [4.0]],
        },
        a: Mat {
            data: [[1.0, 1.0], [-1.0, 0.0], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]],
        },
        b: Mat {
            data: [[1.0], [0.5], [0.0], [0.0], [0.0], [0.0]],
        },
        active_rows: 2,
    }
}

/// Runs one input and checks the outcome without reusing solver arithmetic.
/// An unwind fails the test, and the panic output follows the printed input.
fn checked(state: f64, limit: f64, input: QpProblem<2, 6>) -> FilterOutcome<2> {
    println!("input: state={state:e} limit={limit:e} {input:?}");
    let outcome = filter(limit).filter(&Mat { data: [[state]] }, input, 8, 16);
    match outcome {
        FilterOutcome::Optimal(ColVec { data: u }) => {
            assert!(u.iter().all(|[v]| v.is_finite() && v.abs() <= limit));
            for (row, [bound]) in input.a.data.iter().zip(input.b.data).take(input.active_rows) {
                let terms = [row[0] * u[0][0], row[1] * u[1][0]];
                let size = terms[0].abs() + terms[1].abs() + bound.abs();
                let excess = terms[0] + terms[1] - bound;
                assert!(excess <= 1e-6 * size.max(1.0), "violated {row:?} {u:?}");
            }
        }
        FilterOutcome::FallbackBraking { control, .. } => assert_eq!(control.data, BRAKING),
    }
    outcome
}

#[test]
fn exactly_full_and_one_past_full_capacity() {
    let full = checked(0.0, 2.0, problem());
    assert!(matches!(full, FilterOutcome::Optimal(_)), "{full:?}");

    let mut over = problem();
    over.active_rows = 3;
    let expected = FilterOutcome::FallbackBraking {
        control: Mat { data: BRAKING },
        reason: FallbackReason::RowCapacityExceeded,
    };
    assert_eq!(checked(0.0, 2.0, over), expected);
}
