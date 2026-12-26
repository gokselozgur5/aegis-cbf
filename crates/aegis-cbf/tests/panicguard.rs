//! Numerical and capacity boundaries of the public shield interface.

use aegis_cbf::fallback::{BrakingFilter, FallbackReason, FilterOutcome};
use aegis_linalg::Mat;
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

#[test]
fn exactly_full_and_one_past_full_capacity() {
    let full = filter(2.0).filter(&Mat { data: [[0.0]] }, problem(), 8, 16);
    assert!(matches!(full, FilterOutcome::Optimal(_)), "{full:?}");

    let mut over = problem();
    over.active_rows = 3;
    let expected = FilterOutcome::FallbackBraking {
        control: Mat { data: BRAKING },
        reason: FallbackReason::RowCapacityExceeded,
    };
    let outcome = filter(2.0).filter(&Mat { data: [[0.0]] }, over, 8, 16);
    assert_eq!(outcome, expected);
}
