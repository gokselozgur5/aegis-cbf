use aegis_linalg::Mat;
use aegis_qp::{ActiveSetStep::Advance, QpProblem};

fn check_trace(target: [f64; 2], steps: [(f64, Option<usize>); 2]) {
    let input = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: target.map(|value| [-value]),
        },
        a: Mat {
            data: [[1.0, 0.0], [2.0, 0.0], [0.0, 1.0]],
        },
        b: Mat {
            data: [[1.0], [2.0], [1.0]],
        },
        active_rows: 3,
    };
    for run in 0..8 {
        let context = format!("input {input:?}, cold run {run}");
        let bits = |actual: f64, expected: f64, field: &str| {
            assert_eq!(actual.to_bits(), expected.to_bits(), "{context}: {field}");
        };
        let mut trace = Vec::new();
        input
            .solve_active_set_with_trace(0, 3, |step| trace.push(step))
            .unwrap_or_else(|error| panic!("{context}: {error:?}"));
        assert_eq!(trace.len(), steps.len(), "{context}: step count");
        for (index, (step, (expected_fraction, expected_row))) in
            trace.into_iter().zip(steps).enumerate()
        {
            let Advance { fraction, blocker } = step else {
                panic!("{context}: step {index} kind: expected Advance, got {step:?}");
            };
            bits(
                fraction,
                expected_fraction,
                &format!("step {index} fraction"),
            );
            assert_eq!(blocker, expected_row, "{context}: step {index} blocker");
        }
    }
}

#[test]
fn edge_trajectory_repeats_bit_for_bit() {
    // From the origin, x hits its bound halfway; y then reaches its unconstrained minimum.
    check_trace([2.0, 0.5], [(0.5, Some(0)), (1.0, None)]);
}
