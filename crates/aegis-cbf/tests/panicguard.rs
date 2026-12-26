//! Numerical and capacity boundaries of the public shield interface.

use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::fallback::{BrakingFilter, FallbackReason, FilterOutcome};
use aegis_cbf::lie::{first_order_row, LieError};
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
            data: [
                [1.0, 1.0],
                [-1.0, 0.0],
                [0.0; 2],
                [0.0; 2],
                [0.0; 2],
                [0.0; 2],
            ],
        },
        b: Mat {
            data: [[1.0], [0.5], [0.0], [0.0], [0.0], [0.0]],
        },
        active_rows: 2,
    }
}

/// Whether one hard row is satisfied within a tolerance tied to its magnitude.
/// The tolerance floor is the largest coefficient, capped at 1 for large rows.
/// Only a row whose size overflows is scaled to at most 1/4, since scaling can
/// underflow a small coefficient. A non-finite input counts as violated.
fn row_holds(row: [f64; 2], control: [f64; 2], bound: f64) -> bool {
    let largest = row[0].abs().max(row[1].abs());
    let plain = (row[0] * control[0]).abs() + (row[1] * control[1]).abs() + bound.abs();
    let (norm, cap) = if plain.is_finite() {
        (1.0, 1.0)
    } else {
        (largest.max(bound.abs()), 0.25)
    };
    let scaled = |v: f64| v / norm * cap;
    let terms = [scaled(row[0]) * control[0], scaled(row[1]) * control[1]];
    let limit = scaled(bound);
    let size = terms[0].abs() + terms[1].abs() + limit.abs();
    let excess = terms[0] + terms[1] - limit;
    excess.is_finite() && excess <= 1e-6 * size.max(scaled(largest.min(1.0)))
}

/// Runs one input and checks the outcome without reusing solver arithmetic.
/// An unwind fails the test, and the panic output follows the printed input.
fn checked(state: f64, limit: f64, input: QpProblem<2, 6>) -> FilterOutcome<2> {
    println!("input: state={state:e} limit={limit:e} {input:?}");
    let outcome = filter(limit).filter(&Mat { data: [[state]] }, input, 8, 16);
    match outcome {
        FilterOutcome::Optimal(ColVec { data: u }) => {
            assert!(u.iter().all(|[v]| v.is_finite() && v.abs() <= limit));
            for (row, [bound]) in input
                .a
                .data
                .iter()
                .zip(input.b.data)
                .take(input.active_rows)
            {
                let control = [u[0][0], u[1][0]];
                assert!(row_holds(*row, control, bound), "violated {row:?} {u:?}");
            }
        }
        FilterOutcome::FallbackBraking { control, .. } => assert_eq!(control.data, BRAKING),
    }
    outcome
}

#[test]
fn row_that_overflows_counts_as_violated() {
    const M: f64 = f64::MAX;
    assert!(!row_holds([M, 0.0], [2.0, 0.0], 1.0));
    assert!(!row_holds([M, M], [1.0, 1.0], 1.0));
    assert!(!row_holds([M, -0.5 * M], [1.0, 1.0], -0.4 * M));
    assert!(row_holds([1.0, 1.0], [0.5, 0.5], 1.0));
    assert!(!row_holds([1.0, 1.0], [1.0, 1.0], 1.0));
}

#[test]
fn row_is_judged_at_its_own_magnitude() {
    assert!(!row_holds([1e-10, 0.0], [2.0, 0.0], 0.0));
    assert!(row_holds([f64::MAX, f64::MAX], [1.0, -1.0], 1.0));
    assert!(!row_holds([1e10, 0.0], [1e-7, 0.0], 1.0));
    assert!(!row_holds([1e300, 1e-100], [0.0, 1e200], 0.0));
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

const SUBNORMAL: f64 = f64::from_bits(1);
const EXTREMES: [f64; 7] = [
    0.0,
    SUBNORMAL,
    -SUBNORMAL,
    f64::MIN_POSITIVE,
    -f64::MIN_POSITIVE,
    f64::MAX,
    -f64::MAX,
];

#[test]
fn extreme_value_in_each_input_slot() {
    let slots: [fn(&mut QpProblem<2, 6>, f64); 7] = [
        |p, v| p.h.data[0][0] = v,
        |p, v| (p.h.data[0][1], p.h.data[1][0]) = (v, v),
        |p, v| p.c.data[0][0] = v,
        |p, v| p.a.data[0][0] = v,
        |p, v| p.a.data[0] = [v; 2],
        |p, v| p.b.data[0][0] = v,
        |p, v| p.b.data[1][0] = v,
    ];
    for value in EXTREMES {
        checked(value, 2.0, problem());
        checked(0.0, value.abs(), problem());
        for slot in slots {
            let mut input = problem();
            slot(&mut input, value);
            checked(value, 2.0, input);
            checked(value, f64::MAX, input);
        }
    }
}

struct Scalar(f64, f64);
impl ControlAffineSystem<1, 1> for Scalar {
    fn drift(&self, _: &ColVec<1>) -> ColVec<1> {
        Mat { data: [[self.0]] }
    }
    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 1> {
        Mat { data: [[self.1]] }
    }
}

impl BarrierConstraint<1> for Scalar {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        (state.data[0][0], Mat { data: [[1.0]] })
    }
}

#[test]
fn row_normalization_at_zero_and_extreme_denominators() {
    for (drift, authority) in EXTREMES.iter().flat_map(|&d| EXTREMES.map(|g| (d, g))) {
        println!("input: drift={drift:e} authority={authority:e}");
        let model = Scalar(drift, authority);
        match first_order_row(&model, &model, &Mat { data: [[0.0]] }, |h| h) {
            Ok(Some(row)) if authority != 0.0 && row.b.is_finite() => {
                assert_eq!(row.a.data[0][0], -authority.signum())
            }
            Ok(None) => assert!(authority == 0.0 && drift >= 0.0),
            Err(LieError::NoControlAuthority) => assert!(authority == 0.0 && drift < 0.0),
            Err(LieError::UnrepresentableRow) => assert!(authority != 0.0 && drift != 0.0),
            other => panic!("unexpected {other:?}"),
        }
    }
}
