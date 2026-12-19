use aegis_linalg::Mat;
use aegis_qp::QpProblem;

#[test]
fn rounded_blocking_step_stays_feasible() {
    let problem = QpProblem {
        h: Mat { data: [[1.0]] },
        c: Mat { data: [[-11.0]] },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[0.1]] },
        active_rows: 1,
    };
    let solution = problem.solve_active_set(0, 2).unwrap();
    assert!(solution.primal.data[0][0] <= 0.1);
    assert!((solution.primal.data[0][0] - 0.1).abs() < 1e-14);
    assert!((solution.multipliers.data[0][0] - 10.9).abs() < 1e-14);
}

fn box_corner(target: [f64; 2]) -> QpProblem<2, 3> {
    QpProblem {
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
    }
}

#[test]
fn solves_known_interior_edge_and_corner() {
    for (target, primal, dual) in [
        ([0.25, 0.5], [[0.25], [0.5]], [[0.0], [0.0], [0.0]]),
        ([2.0, 0.5], [[1.0], [0.5]], [[1.0], [0.0], [0.0]]),
        ([2.0, 2.0], [[1.0], [1.0]], [[1.0], [0.0], [1.0]]),
    ] {
        let solution = box_corner(target).solve_active_set(0, 3).unwrap();
        assert_eq!(solution.primal.data, primal);
        assert_eq!(solution.multipliers.data, dual);
        assert!(solution.residuals.passes());
    }
}

#[test]
fn trace_releases_the_first_face_and_repeats() {
    use aegis_qp::ActiveSetStep::{Advance, Release};

    let problem = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-1.0], [-2.0]],
        },
        a: Mat {
            data: [[1.0, 0.0], [1.0, 1.0]],
        },
        b: Mat {
            data: [[0.625], [2.0]],
        },
        active_rows: 2,
    };
    let expected = [
        Advance {
            fraction: 0.625,
            blocker: Some(0),
        },
        Advance {
            fraction: 1.0 / 6.0,
            blocker: Some(1),
        },
        Release { row: 0 },
        Advance {
            fraction: 1.0,
            blocker: None,
        },
    ];
    for _ in 0..2 {
        let mut trace = Vec::new();
        let solution = problem
            .solve_active_set_with_trace(0, 5, |step| trace.push(step))
            .unwrap();
        assert_eq!(trace, expected);
        assert_eq!(solution.primal.data, [[0.5], [1.5]]);
        assert_eq!(solution.multipliers.data, [[0.0], [0.5]]);
    }
}

#[test]
fn iteration_exhaustion_never_returns_a_candidate() {
    use aegis_qp::ActiveSetError::IterationLimitReached;

    let mut stationary = box_corner([0.0, 0.0]);
    stationary.active_rows = 0;
    assert_eq!(
        stationary.solve_active_set(0, 0),
        Err(IterationLimitReached)
    );

    let mut transitions = 0;
    let result = box_corner([2.0, 2.0]).solve_active_set_with_trace(0, 1, |_| transitions += 1);
    assert_eq!(result, Err(IterationLimitReached));
    assert_eq!(transitions, 1);
}

#[test]
fn phase_one_budget_and_invalid_inputs_are_explicit() {
    use aegis_linalg::AegisError;
    use aegis_qp::ActiveSetError::FeasibleStart;

    let mut problem = box_corner([0.0, 0.0]);
    problem.b.data[0][0] = -1.0;
    assert_eq!(
        problem.solve_active_set(0, 2),
        Err(FeasibleStart(AegisError::IterationLimitReached))
    );
    let solution = problem.solve_active_set(1, 2).unwrap();
    assert_eq!(solution.primal.data, [[-1.0], [0.0]]);
    assert_eq!(solution.multipliers.data, [[1.0], [0.0], [0.0]]);

    problem.c.data[0][0] = f64::INFINITY;
    assert_eq!(
        problem.solve_active_set(1, 2),
        Err(FeasibleStart(AegisError::NonFiniteInput))
    );
}

#[test]
fn tied_blockers_follow_original_row_order() {
    use aegis_qp::ActiveSetStep::Advance;

    let mut trace = Vec::new();
    box_corner([2.0, 2.0])
        .solve_active_set_with_trace(0, 3, |step| trace.push(step))
        .unwrap();
    assert_eq!(
        trace,
        [
            Advance {
                fraction: 0.5,
                blocker: Some(0)
            },
            Advance {
                fraction: 0.0,
                blocker: Some(2)
            },
        ]
    );
}

#[test]
fn stationary_point_of_indefinite_objective_is_rejected() {
    use aegis_linalg::AegisError;
    use aegis_qp::{ActiveSetError, DirectionError};

    let mut problem = box_corner([0.0, 0.0]);
    problem.h.data[0][0] = -1.0;
    assert_eq!(
        problem.solve_active_set(0, 1),
        Err(ActiveSetError::Direction(DirectionError::Hessian(
            AegisError::NotPositiveDefinite,
        )))
    );
}

#[test]
fn rounded_active_faces_reach_certified_optima() {
    let problem = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-1.0], [-5.0]],
        },
        a: Mat { data: [[1.0, 1.0]] },
        b: Mat { data: [[1.0]] },
        active_rows: 1,
    };
    let solution = problem.solve_active_set(16, 32).unwrap();
    let [[x], [y]] = solution.primal.data;
    assert!(x + y <= 1.0);
    assert!(solution.residuals.passes());
    assert!((x + 1.5).abs() < 1e-14);
    assert!((y - 2.5).abs() < 1e-14);
    assert!((solution.multipliers.data[0][0] - 2.5).abs() < 1e-14);

    let scale = 8_589_934_592.0;
    let bound = 0.1 * scale;
    let problem = QpProblem {
        h: Mat { data: [[1.0]] },
        c: Mat {
            data: [[-11.0 * scale]],
        },
        a: Mat { data: [[1.0]] },
        b: Mat { data: [[bound]] },
        active_rows: 1,
    };
    let solution = problem.solve_active_set(16, 32).unwrap();
    assert!(solution.primal.data[0][0] <= bound);
    assert!(solution.residuals.passes());
    assert_eq!(solution.primal.data[0][0], bound);
    assert_eq!(solution.multipliers.data[0][0], 11.0 * scale - bound);
}

#[test]
fn rounded_blocker_with_negative_non_unit_coefficient() {
    let scale = 8_589_934_592.0;
    let bound = 0.2 * scale;
    let problem = QpProblem {
        h: Mat { data: [[1.0]] },
        c: Mat {
            data: [[11.0 * scale]],
        },
        a: Mat { data: [[-2.0]] },
        b: Mat { data: [[bound]] },
        active_rows: 1,
    };
    let solution = problem.solve_active_set(0, 2).unwrap();
    let x = solution.primal.data[0][0];
    assert!(-2.0 * x <= bound);
    assert!(solution.residuals.passes());
    assert_eq!(x, -bound / 2.0);
    assert_eq!(solution.multipliers.data[0][0], (11.0 * scale + x) / 2.0);
}

#[test]
fn one_row_solutions_match_analytic_projections() {
    for [a, c] in [
        [1.0, 1.0],
        [1.0, 2.0],
        [2.0, 1.0],
        [1.0, 3.0],
        [2.0, 3.0],
        [3.0, 1.0],
        [3.0, 2.0],
    ] {
        for b in [0.1, 1.0, 1.5, 2.0, 5.0] {
            for m in 1..=10 {
                for n in 1..=10 {
                    let (m, n) = (f64::from(m), f64::from(n));
                    let problem = QpProblem {
                        h: Mat {
                            data: [[1.0, 0.0], [0.0, 1.0]],
                        },
                        c: Mat { data: [[-m], [-n]] },
                        a: Mat { data: [[a, c]] },
                        b: Mat { data: [[b]] },
                        active_rows: 1,
                    };
                    let case = || format!("row=[{a}, {c}], b={b}, target=[{m}, {n}]");
                    let solution = problem
                        .solve_active_set(0, 32)
                        .unwrap_or_else(|error| panic!("{}: {error:?}", case()));
                    let lambda = ((a * m + c * n - b) / (a * a + c * c)).max(0.0);
                    let [[x], [y]] = solution.primal.data;
                    assert!((x - (m - a * lambda)).abs() < 1e-12, "{}: x={x}", case());
                    assert!((y - (n - c * lambda)).abs() < 1e-12, "{}: y={y}", case());
                    assert!(a * x + c * y <= b, "{}: primal=[{x}, {y}]", case());
                    assert!(
                        solution.residuals.passes(),
                        "{}: {:?}",
                        case(),
                        solution.residuals
                    );
                }
            }
        }
    }
}

#[test]
fn coupled_active_corner_is_strictly_feasible() {
    assert_coupled_corner(&coupled_corner(), [4.0, 0.0, 2.5]);
}

#[test]
fn permuted_coupled_corner_preserves_multiplier_order() {
    let mut problem = coupled_corner();
    problem.a.data.swap(0, 2);
    problem.b.data.swap(0, 2);
    assert_coupled_corner(&problem, [2.5, 0.0, 4.0]);
}

fn coupled_corner() -> QpProblem<2, 3> {
    QpProblem {
        h: Mat {
            data: [[6.25, 0.9375], [0.9375, 5.5]],
        },
        c: Mat {
            data: [[-49.078125], [0.5625]],
        },
        a: Mat {
            data: [[1.0, -1.0], [1.0, 0.5], [1.0, 1.5]],
        },
        b: Mat {
            data: [[8.25], [8.375], [5.125]],
        },
        active_rows: 3,
    }
}

fn assert_coupled_corner(problem: &QpProblem<2, 3>, expected_dual: [f64; 3]) {
    let solution = problem.solve_active_set(0, 64).unwrap();
    let [[x], [y]] = solution.primal.data;
    assert!((x - 7.0).abs() < 1e-12);
    assert!((y + 1.25).abs() < 1e-12);
    for (&[a, b], &[bound]) in problem.a.data.iter().zip(&problem.b.data) {
        assert!(a * x + b * y <= bound);
    }
    for ([actual], expected) in solution.multipliers.data.into_iter().zip(expected_dual) {
        assert!((actual - expected).abs() < 1e-12);
    }
    assert!(solution.residuals.stationarity < 1e-12);
    assert_eq!(solution.residuals.primal_violation, 0.0);
    assert!(solution.residuals.complementarity < 1e-12);
    assert!(solution.residuals.passes());
}

#[test]
fn opposing_faces_reach_a_feasible_corner_under_reflection() {
    use aegis_qp::{ActiveSetError::IterationLimitReached, ActiveSetStep::Advance};

    for [sx, sy] in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]] {
        let problem = QpProblem {
            h: Mat {
                data: [[1.0, 0.0], [0.0, 1.0]],
            },
            c: Mat {
                data: [[-2.75 * sx], [-3.5 * sy]],
            },
            a: Mat {
                data: [[3.0 * sx, 2.0 * sy], [-3.0 * sx, -sy]],
            },
            b: Mat { data: [[0.25]; 2] },
            active_rows: 2,
        };
        let mut trace = Vec::new();
        let limited = problem.solve_active_set_with_trace(16, 2, |step| trace.push(step));
        assert_eq!(limited, Err(IterationLimitReached));
        assert!(matches!(
            trace.as_slice(),
            [
                Advance {
                    blocker: Some(0),
                    ..
                },
                Advance {
                    blocker: Some(1),
                    ..
                }
            ]
        ));

        let solution = problem
            .solve_active_set(16, 32)
            .unwrap_or_else(|error| panic!("reflection [{sx}, {sy}]: {error:?}"));
        let [[x], [y]] = solution.primal.data;
        assert!((x + 0.25 * sx).abs() < 1e-12);
        assert!((y - 0.5 * sy).abs() < 1e-12);
        for (&[a, b], &[bound]) in problem.a.data.iter().zip(&problem.b.data) {
            assert!(a * x + b * y <= bound);
        }
        let [[first], [second]] = solution.multipliers.data;
        assert!((first - 2.0).abs() < 1e-12);
        assert!((second - 1.0).abs() < 1e-12);
        assert!(solution.residuals.passes());
    }
}

#[test]
fn opposing_faces_reach_a_translated_corner() {
    assert_translated_corner([1.0, 1.0]);
}

#[test]
fn translated_opposing_faces_are_invariant_under_row_scaling() {
    for scales in [[2.0, 0.5], [0.5, 2.0]] {
        assert_translated_corner(scales);
    }
}

fn assert_translated_corner([first_scale, second_scale]: [f64; 2]) {
    let problem = QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[2.0], [-2.0]],
        },
        a: Mat {
            data: [
                [3.0 * first_scale, 2.0 * first_scale],
                [-3.0 * second_scale, -second_scale],
            ],
        },
        b: Mat {
            data: [[-17.0 * first_scale], [16.0 * second_scale]],
        },
        active_rows: 2,
    };
    let solution = problem.solve_active_set(1024, 32).unwrap();
    let [[x], [y]] = solution.primal.data;
    assert!((x + 5.0).abs() < 1e-12);
    assert!((y + 1.0).abs() < 1e-12);
    for (&[a, b], &[bound]) in problem.a.data.iter().zip(&problem.b.data) {
        assert!(a * x + b * y <= bound);
    }
    let [[first], [second]] = solution.multipliers.data;
    assert!((first * first_scale - 2.0).abs() < 1e-12);
    assert!((second * second_scale - 1.0).abs() < 1e-12);
    assert!(solution.residuals.passes());
}
