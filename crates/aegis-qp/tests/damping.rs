#![forbid(unsafe_code)]

use aegis_linalg::{AegisError, Mat};
use aegis_qp::{DirectionError, QpProblem, WarmStartError};

// The angle between the rows is twice the arctangent of the slope.
const SLOPES: [f64; 6] = [0.125, 1e-2, 1e-4, 1e-6, 1e-9, 0.0];
const TOLERANCE: f64 = 1e-7;

fn corner(slope: f64) -> QpProblem<2, 2> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-2.0], [0.0]],
        },
        a: Mat {
            data: [[1.0, -slope], [1.0, slope]],
        },
        b: Mat { data: [[0.0]; 2] },
        active_rows: 2,
    }
}

#[test]
fn strict_working_set_reports_loss_of_conditioning() {
    for slope in SLOPES {
        let problem = corner(slope);
        let result = problem.search_direction(&problem.b, &[0, 1], TOLERANCE, 1e-12);
        let expected = if slope == 0.0 {
            Some(DirectionError::InvalidWarmStart(
                WarmStartError::DependentRow { row: 1 },
            ))
        } else if slope == 1e-9 {
            Some(DirectionError::SchurComplement(
                AegisError::NotPositiveDefinite,
            ))
        } else {
            None
        };
        assert_eq!(result.as_ref().err().copied(), expected, "slope={slope:e}");
        if let Ok(direction) = result {
            for [step] in direction.step.data {
                assert!(step.abs() < TOLERANCE, "slope={slope:e}, step={step:e}");
            }
        }
    }
}
