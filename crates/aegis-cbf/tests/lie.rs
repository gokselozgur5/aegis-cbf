use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::lie::{first_order_row, LieError};
use aegis_linalg::{ColVec, Mat};

struct Scalar {
    drift: f64,
    control: f64,
}

impl ControlAffineSystem<1, 1> for Scalar {
    fn drift(&self, _: &ColVec<1>) -> ColVec<1> {
        Mat {
            data: [[self.drift]],
        }
    }

    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 1> {
        Mat {
            data: [[self.control]],
        }
    }
}

struct Position;

impl BarrierConstraint<1> for Position {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        (state.data[0][0], Mat { data: [[1.0]] })
    }
}

#[test]
fn scalar_row_matches_analytic_lower_bound() {
    let system = Scalar {
        drift: -7.0,
        control: 2.0,
    };
    let row = first_order_row(&system, &Position, &Mat { data: [[1.0]] }, |h| 3.0 * h)
        .unwrap()
        .unwrap();
    assert_eq!(row.a.data, [[-1.0]]);
    assert_eq!(row.b, -2.0);
    for input in [1.0, 2.0, 3.0] {
        assert_eq!(row.a.data[0][0] * input <= row.b, input >= 2.0);
    }
}

#[test]
fn zero_authority_distinguishes_satisfied_and_impossible_drift() {
    let state = Mat { data: [[1.0]] };
    for drift in [-1.0, 0.0] {
        let system = Scalar {
            drift,
            control: 0.0,
        };
        assert_eq!(first_order_row(&system, &Position, &state, |h| h), Ok(None));
    }
    let system = Scalar {
        drift: -2.0,
        control: -0.0,
    };
    assert_eq!(
        first_order_row(&system, &Position, &state, |h| h),
        Err(LieError::NoControlAuthority)
    );
}
