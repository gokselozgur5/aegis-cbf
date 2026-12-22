use aegis_linalg::{ldlt, ldlt_damped, AegisError, BatchSolveError, Mat};

#[test]
fn batch_matches_scalar_solves_for_mixed_magnitudes() {
    let factors = ldlt_damped(
        &Mat {
            data: [[4.0, 1.0], [1.0, 3.0]],
        },
        0.125,
    )
    .unwrap();
    let rhs = Mat {
        data: [[2.0, 1e-100, -1e100], [-3.0, 4e-100, 2e100]],
    };
    let mut output = rhs;
    factors.solve_batch(&rhs, &mut output).unwrap();

    for column in 0..3 {
        let scalar = factors
            .solve(&Mat {
                data: [[rhs.data[0][column]], [rhs.data[1][column]]],
            })
            .unwrap();
        let actual = [[output.data[0][column]], [output.data[1][column]]];
        assert_eq!(actual, scalar.data);
    }
}

#[test]
fn failure_preserves_completed_and_untouched_columns() {
    let factors = ldlt(&Mat {
        data: [[2.0, 0.0], [0.0, 4.0]],
    })
    .unwrap();
    let rhs = Mat {
        data: [[2.0, 6.0, 10.0], [8.0, f64::NAN, 12.0]],
    };
    let mut output = Mat {
        data: [[-10.0, -20.0, -30.0], [-40.0, -50.0, -60.0]],
    };

    assert_eq!(
        factors.solve_batch(&rhs, &mut output),
        Err(BatchSolveError {
            column: 1,
            error: AegisError::NonFiniteInput,
        })
    );
    assert_eq!(output.data, [[1.0, -20.0, -30.0], [2.0, -50.0, -60.0]]);
}
