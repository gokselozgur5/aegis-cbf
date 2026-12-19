use aegis_cbf::affine::{
    evaluate_barrier, evaluate_dynamics, BarrierConstraint, ControlAffineSystem,
};
use aegis_linalg::{ColVec, Mat};

struct Integrator;

impl ControlAffineSystem<2, 2> for Integrator {
    fn drift(&self, state: &ColVec<2>) -> ColVec<2> {
        Mat {
            data: [[state.data[1][0]], [0.0]],
        }
    }

    fn actuation(&self, _: &ColVec<2>) -> Mat<2, 2> {
        Mat {
            data: [[0.0, 2.0], [1.0, 0.0]],
        }
    }
}

impl BarrierConstraint<2> for Integrator {
    fn value_and_gradient(&self, state: &ColVec<2>) -> (f64, ColVec<2>) {
        let position = state.data[0][0];
        (
            1.0 - position * position,
            Mat {
                data: [[-2.0 * position], [0.0]],
            },
        )
    }
}

#[test]
fn evaluates_analytic_integrator_and_barrier() {
    let state = Mat {
        data: [[2.0], [3.0]],
    };
    let (drift, input) = evaluate_dynamics(&Integrator, &state).unwrap();
    assert_eq!(drift.data, [[3.0], [0.0]]);
    assert_eq!(input.data, [[0.0, 2.0], [1.0, 0.0]]);

    let (value, gradient) = evaluate_barrier(&Integrator, &state).unwrap();
    assert_eq!(value, -3.0);
    assert_eq!(gradient.data, [[-4.0], [0.0]]);
}

struct Outputs(f64, f64, f64, f64);

impl ControlAffineSystem<1, 1> for Outputs {
    fn drift(&self, state: &ColVec<1>) -> ColVec<1> {
        assert!(state.data[0][0].is_finite());
        Mat { data: [[self.0]] }
    }

    fn actuation(&self, state: &ColVec<1>) -> Mat<1, 1> {
        assert!(state.data[0][0].is_finite() && self.0.is_finite());
        Mat { data: [[self.1]] }
    }
}

impl BarrierConstraint<1> for Outputs {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        assert!(state.data[0][0].is_finite());
        (self.2, Mat { data: [[self.3]] })
    }
}

#[test]
fn rejects_nonfinite_state_and_outputs() {
    use aegis_cbf::affine::EvaluationError::*;

    let outputs = Outputs(f64::NAN, f64::INFINITY, f64::NAN, f64::NEG_INFINITY);
    for nonfinite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let invalid = Mat {
            data: [[nonfinite]],
        };
        assert_eq!(evaluate_dynamics(&outputs, &invalid), Err(NonFiniteState));
        assert_eq!(evaluate_barrier(&outputs, &invalid), Err(NonFiniteState));
    }

    let state = Mat { data: [[0.0]] };
    assert_eq!(evaluate_dynamics(&outputs, &state), Err(NonFiniteDrift));
    assert_eq!(
        evaluate_barrier(&outputs, &state),
        Err(NonFiniteBarrierValue)
    );

    let outputs = Outputs(0.0, f64::INFINITY, 0.0, f64::NEG_INFINITY);
    assert_eq!(
        evaluate_dynamics(&outputs, &state),
        Err(NonFiniteInputMatrix)
    );
    assert_eq!(
        evaluate_barrier(&outputs, &state),
        Err(NonFiniteBarrierGradient)
    );
}
