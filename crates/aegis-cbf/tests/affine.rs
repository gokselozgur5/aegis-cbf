use aegis_cbf::affine::{
    evaluate_barrier, evaluate_dynamics, BarrierConstraint, ControlAffineSystem,
};
use aegis_linalg::{ColVec, Mat};

struct Integrator;

impl ControlAffineSystem<2, 2> for Integrator {
    fn dynamics(&self, state: &ColVec<2>) -> (ColVec<2>, Mat<2, 2>) {
        (
            Mat {
                data: [[state.data[1][0]], [0.0]],
            },
            Mat {
                data: [[0.0, 2.0], [1.0, 0.0]],
            },
        )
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
