use aegis_linalg::{AegisError, Mat};
use aegis_qp::QpProblem;

fn problem<const M: usize>(a: [[f64; 2]; M], b: [f64; M]) -> QpProblem<2, M> {
    QpProblem {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat { data: [[0.0]; 2] },
        a: Mat { data: a },
        b: Mat {
            data: b.map(|bound| [bound]),
        },
        active_rows: M,
    }
}

#[test]
fn leaves_a_diagonal_boundary_at_the_origin() {
    let qp = problem([[1.0, 1.0]], [0.0]);
    let [[x], [y]] = qp.feasible_start(1).unwrap().data;
    assert!(x + y < 0.0);
}

#[test]
fn finds_a_strict_interior_point_in_a_shifted_box() {
    let qp = problem(
        [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]],
        [4.0, -2.0, -1.0, 3.0],
    );
    let [[x], [y]] = qp.feasible_start(2).unwrap().data;
    assert!(2.0 < x && x < 4.0);
    assert!(-3.0 < y && y < -1.0);
    assert_eq!(qp.feasible_start(1), Err(AegisError::IterationLimitReached));
}

#[test]
fn certifies_opposite_planes_even_with_no_projection_budget() {
    let qp = problem([[1.0, 0.0], [-1.0, 0.0]], [1.0, -2.0]);
    assert_eq!(qp.feasible_start(0), Err(AegisError::PrimalInfeasible));
}

#[test]
fn finds_an_interior_point_with_one_representable_coordinate() {
    let lower = 1.0_f64;
    let interior = lower.next_up();
    let upper = interior.next_up();
    let qp = problem([[1.0, 0.0], [-1.0, 0.0]], [upper, -lower]);
    assert_eq!(
        qp.feasible_start(1),
        Ok(Mat {
            data: [[interior], [0.0]]
        })
    );
}

#[test]
fn handles_empty_and_constant_constraints() {
    let origin = Mat { data: [[0.0]; 2] };
    assert_eq!(problem([], []).feasible_start(0), Ok(origin));

    let mut qp = problem([[0.0; 2]; 2], [0.0, -1.0]);
    qp.active_rows = 1;
    assert_eq!(qp.feasible_start(0), Ok(origin));
    qp.active_rows = 2;
    assert_eq!(qp.feasible_start(0), Err(AegisError::PrimalInfeasible));
}

#[test]
fn reports_invalid_capacity_and_nonfinite_problem_data() {
    let mut qp = problem([[1.0, 0.0]], [f64::NAN]);
    qp.active_rows = 2;
    assert_eq!(
        qp.feasible_start(0),
        Err(AegisError::ActiveRowCapacityExceeded)
    );
    qp.active_rows = 1;
    assert_eq!(qp.feasible_start(0), Err(AegisError::NonFiniteInput));
}

#[test]
fn reports_nonfinite_projection_arithmetic() {
    let qp = problem([[f64::MIN_POSITIVE, 0.0]], [-f64::MAX]);
    assert_eq!(qp.feasible_start(1), Err(AegisError::NonFiniteInput));
}

#[test]
fn exhausts_the_budget_when_constraints_only_allow_a_boundary_point() {
    let qp = problem([[1.0, 0.0], [-1.0, 0.0]], [0.0, 0.0]);
    assert_eq!(qp.feasible_start(4), Err(AegisError::IterationLimitReached));
}

#[test]
fn certifies_scaled_opposing_planes_at_zero_budget() {
    for (normals, bounds) in [
        ([[1.0, 0.0], [-2.0, 0.0]], [1.0, -4.0]),
        ([[2.0, -4.0], [-3.0, 6.0]], [2.0, -6.0]),
    ] {
        assert_eq!(
            problem(normals, bounds).feasible_start(0),
            Err(AegisError::PrimalInfeasible)
        );
    }
}

#[test]
fn certifies_products_outside_the_binary64_range() {
    for scale in [f64::from_bits(1), f64::MAX / 4.0] {
        let qp = problem(
            [[scale, -scale], [-2.0 * scale, 2.0 * scale]],
            [scale, -4.0 * scale],
        );
        assert_eq!(qp.feasible_start(0), Err(AegisError::PrimalInfeasible));
    }
}

#[test]
fn certifies_a_bound_gap_smaller_than_product_rounding() {
    let epsilon = f64::EPSILON;
    let qp = problem(
        [[1.0, 0.0], [-(1.0 - epsilon), -0.0]],
        [1.0 + epsilon, -1.0],
    );
    assert_eq!(qp.feasible_start(0), Err(AegisError::PrimalInfeasible));
}

#[test]
fn does_not_certify_almost_parallel_planes_from_rounded_products() {
    let epsilon = f64::EPSILON;
    let qp = problem(
        [[1.0, 1.0 + epsilon], [-(1.0 - epsilon), -1.0]],
        [0.0, -1.0],
    );
    assert_eq!(qp.feasible_start(0), Err(AegisError::IterationLimitReached));
}

#[test]
fn preserves_budget_exhaustion_for_scaled_touching_bounds() {
    let qp = problem([[1.0, 0.0], [-2.0, 0.0]], [1.0, -2.0]);
    assert_eq!(qp.feasible_start(0), Err(AegisError::IterationLimitReached));
}

#[test]
fn leaves_a_diagonal_boundary_above_one() {
    let qp = problem([[-1.0, 0.0], [0.0, -1.0], [1.0, -1.0]], [-1.0, -1.0, 0.0]);
    let [[x], [y]] = qp.feasible_start(32).unwrap().data;
    assert!(x.is_finite() && y.is_finite());
    assert!(1.0 < x && x < y);
}

#[test]
fn leaves_a_mirrored_diagonal_boundary_below_minus_one() {
    let qp = problem([[1.0, 0.0], [0.0, 1.0], [-1.0, 1.0]], [-1.0, -1.0, 0.0]);
    assert_eq!(qp.feasible_start(2), Err(AegisError::IterationLimitReached));
    let [[x], [y]] = qp.feasible_start(32).unwrap().data;
    assert!(x.is_finite() && y.is_finite());
    assert!(y < x && x < -1.0);
}

#[test]
fn rechecks_strict_bounds_after_a_stalled_projection_at_the_finite_limit() {
    let bound = -f64::MAX.next_down();
    let qp = problem([[-1.0, 0.0], [0.0, -1.0], [1.0, -1.0]], [bound, bound, 0.0]);
    assert_eq!(qp.feasible_start(3), Err(AegisError::IterationLimitReached));
}

#[test]
fn finds_strict_interior_between_oblique_opposing_rows() {
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            let mut rows = [[3.0 * sx, 2.0 * sy], [-3.0 * sx, -sy]];
            let mut bounds = [-2.5, 2.0];
            for _ in 0..2 {
                let [[x], [y]] = problem(rows, bounds).feasible_start(1024).unwrap().data;
                for ([a, b], bound) in rows.into_iter().zip(bounds) {
                    let value = a * x + b * y;
                    assert!(value < bound, "row {a}, {b}: {value} >= {bound}");
                }
                rows.swap(0, 1);
                bounds.swap(0, 1);
            }
        }
    }
}

#[test]
fn charges_the_pair_correction_and_rechecks_other_rows() {
    let rows = [[3.0, 2.0], [-3.0, -1.0]];
    let bounds = [-2.5, 2.0];
    let qp = problem(rows, bounds);
    assert_eq!(qp.feasible_start(2), Err(AegisError::IterationLimitReached));
    assert_eq!(qp.feasible_start(3), Err(AegisError::IterationLimitReached));
    let [[x], [y]] = qp.feasible_start(4).unwrap().data;
    assert!(3.0 * x + 2.0 * y < bounds[0]);
    assert!(-3.0 * x - y < bounds[1]);

    let touching = problem([rows[0], rows[1], [0.0, -1.0]], [bounds[0], bounds[1], 0.5]);
    assert_eq!(
        touching.feasible_start(4),
        Err(AegisError::IterationLimitReached)
    );
}

#[test]
fn finds_strict_interior_with_exactly_three_steps() {
    let bounds = [-1.0, 0.75];
    let qp = problem([[3.0, 2.0], [-3.0, -1.0]], bounds);
    assert_eq!(qp.feasible_start(2), Err(AegisError::IterationLimitReached));
    let [[x], [y]] = qp.feasible_start(3).unwrap().data;
    assert!(3.0 * x + 2.0 * y < bounds[0]);
    assert!(-3.0 * x - y < bounds[1]);
}
