use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::ecbf::ExponentialGain;
use aegis_cbf::lie::evaluate_lie;
use aegis_linalg::{ColVec, Mat};

struct TripleIntegrator;

impl ControlAffineSystem<3, 1> for TripleIntegrator {
    fn drift(&self, state: &ColVec<3>) -> ColVec<3> {
        let [_, velocity, acceleration] = state.data;
        Mat {
            data: [velocity, acceleration, [0.0]],
        }
    }

    fn actuation(&self, _: &ColVec<3>) -> Mat<3, 1> {
        Mat {
            data: [[0.0], [0.0], [1.0]],
        }
    }
}

struct Coordinate(usize);

impl BarrierConstraint<3> for Coordinate {
    fn value_and_gradient(&self, state: &ColVec<3>) -> (f64, ColVec<3>) {
        let mut gradient = Mat { data: [[0.0]; 3] };
        gradient.data[self.0][0] = 1.0;
        (state.data[self.0][0], gradient)
    }
}

#[test]
fn third_order_inequality_matches_expanded_differential_polynomial() {
    let state = Mat {
        data: [[1.0], [-2.0], [3.0]],
    };
    let [h, dh, ddh] =
        [0, 1, 2].map(|i| evaluate_lie(&TripleIntegrator, &Coordinate(i), &state).unwrap());
    let gain = ExponentialGain::<4>::from_poles(&[-1.0, -2.0, -3.0]).unwrap();
    let drift_chain = [h.value, h.drift, dh.drift];
    let control_chain = [h.control, dh.control, ddh.control];
    let row = gain.row(&drift_chain, ddh.drift, &control_chain).unwrap();

    let [[position], [velocity], [acceleration]] = state.data;
    for jerk in [-3.0, -2.0, -1.0] {
        let direct = jerk + 6.0 * acceleration + 11.0 * velocity + 6.0 * position;
        assert_eq!(row.b - row.a.data[0][0] * jerk, direct);
    }
}
