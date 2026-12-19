use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem, EvaluationError};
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

struct Coupled;

impl ControlAffineSystem<2, 2> for Coupled {
    fn drift(&self, _: &ColVec<2>) -> ColVec<2> {
        Mat {
            data: [[1.0], [3.0]],
        }
    }

    fn actuation(&self, _: &ColVec<2>) -> Mat<2, 2> {
        Mat {
            data: [[2.0, 1.0], [1.0, 6.0]],
        }
    }
}

impl BarrierConstraint<2> for Coupled {
    fn value_and_gradient(&self, state: &ColVec<2>) -> (f64, ColVec<2>) {
        let [[x], [y]] = state.data;
        (
            2.0 * x - y,
            Mat {
                data: [[2.0], [-1.0]],
            },
        )
    }
}

#[test]
fn coupled_row_matches_analytic_half_space() {
    let state = Mat {
        data: [[2.0], [1.0]],
    };
    let row = first_order_row(&Coupled, &Coupled, &state, |h| h)
        .unwrap()
        .unwrap();
    let [[a, b]] = row.a.data;
    assert_eq!([a, b, row.b], [-0.75, 1.0, 0.5]);
    for (u, v) in [(2.0, 1.0), (2.0, 2.0), (2.0, 3.0), (3.0, 2.0)] {
        assert_eq!(a * u + b * v <= row.b, 3.0 * u - 4.0 * v >= -2.0);
    }
}

#[test]
fn normalization_preserves_extreme_finite_authority() {
    let state = Mat { data: [[0.0]] };
    for control in [f64::from_bits(1), f64::MAX] {
        let system = Scalar {
            drift: -control,
            control,
        };
        let row = first_order_row(&system, &Position, &state, |h| h)
            .unwrap()
            .unwrap();
        assert_eq!(row.a.data, [[-1.0]]);
        assert_eq!(row.b, -1.0);
    }
}

#[test]
fn normalization_rejects_unrepresentable_bounds() {
    let state = Mat { data: [[0.0]] };
    let tiny = f64::from_bits(1);
    for (drift, control) in [(-f64::MAX, tiny), (-tiny, f64::MAX)] {
        let system = Scalar { drift, control };
        assert_eq!(
            first_order_row(&system, &Position, &state, |h| h),
            Err(LieError::UnrepresentableRow)
        );
    }
}

#[test]
fn invalid_model_and_schedule_outputs_are_rejected() {
    let state = Mat { data: [[0.0]] };
    let system = Scalar {
        drift: 0.0,
        control: f64::NAN,
    };
    assert_eq!(
        first_order_row(&system, &Position, &state, |_| panic!(
            "invalid actuation reached schedule"
        )),
        Err(LieError::Evaluation(EvaluationError::NonFiniteInputMatrix))
    );

    let system = Scalar {
        drift: f64::MAX,
        control: 1.0,
    };
    for alpha in [f64::NAN, f64::INFINITY, f64::MAX] {
        assert_eq!(
            first_order_row(&system, &Position, &state, |_| alpha),
            Err(LieError::NonFiniteBound)
        );
    }
}

#[test]
fn nonfinite_lie_derivative_is_rejected() {
    struct ScaledPosition;

    impl BarrierConstraint<1> for ScaledPosition {
        fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
            (2.0 * state.data[0][0], Mat { data: [[2.0]] })
        }
    }

    let system = Scalar {
        drift: 0.0,
        control: f64::MAX,
    };
    let state = Mat { data: [[0.0]] };
    assert_eq!(
        first_order_row(&system, &ScaledPosition, &state, |h| h),
        Err(LieError::NonFiniteDerivative)
    );
}
