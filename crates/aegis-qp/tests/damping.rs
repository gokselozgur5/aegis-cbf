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

#[test]
fn damped_schur_sweep_preserves_original_qp_residuals() {
    const DAMPING: f64 = 1e-9;

    for slope in SLOPES {
        let problem = corner(slope);
        let diagonal = 1.0 + slope * slope;
        let off_diagonal = 1.0 - slope * slope;
        // With H = I, the Schur system is A A^T lambda = -A c.
        let schur = Mat {
            data: [[diagonal, off_diagonal], [off_diagonal, diagonal]],
        };
        let factors = aegis_linalg::ldlt_damped(&schur, DAMPING)
            .unwrap_or_else(|error| panic!("slope={slope:e}, factorization: {error:?}"));
        assert_eq!(factors.damping(), DAMPING, "slope={slope:e}");
        let multipliers = factors
            .solve(&Mat { data: [[2.0]; 2] })
            .unwrap_or_else(|error| panic!("slope={slope:e}, solve: {error:?}"));
        let [[first], [second]] = multipliers.data;
        let primal = [2.0 - (first + second), slope * (first - second)];

        // The origin with multipliers (1, 1) satisfies the original KKT equations.
        // At coincidence only their sum is determined.
        for (column, coordinate) in primal.into_iter().enumerate() {
            assert!(
                coordinate.abs() < TOLERANCE,
                "slope={slope:e}, primal={primal:?}"
            );
            let stationarity = coordinate
                + problem.c.data[column][0]
                + problem.a.data[0][column] * first
                + problem.a.data[1][column] * second;
            assert!(
                stationarity.abs() < TOLERANCE,
                "slope={slope:e}, column={column}, stationarity={stationarity:e}"
            );
        }
        for (row, [multiplier]) in multipliers.data.into_iter().enumerate() {
            let [left, right] = schur.data[row];
            let shifted_residual = left * first + right * second + DAMPING * multiplier - 2.0;
            assert!(
                shifted_residual.abs() < 1e-9,
                "slope={slope:e}, row={row}, shifted Schur residual={shifted_residual:e}"
            );
            let [a, b] = problem.a.data[row];
            let slack = a * primal[0] + b * primal[1] - problem.b.data[row][0];
            assert!(
                slack.abs() < TOLERANCE,
                "slope={slope:e}, row={row}, slack={slack:e}"
            );
            assert!(
                multiplier >= 0.0,
                "slope={slope:e}, row={row}, multiplier={multiplier:e}"
            );
            assert!(
                (multiplier * slack).abs() < TOLERANCE,
                "slope={slope:e}, row={row}, complementarity={:e}",
                multiplier * slack
            );
        }
    }
}
