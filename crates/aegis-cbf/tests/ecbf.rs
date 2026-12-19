use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::ecbf::ExponentialGain;
use aegis_cbf::lie::evaluate_lie;
use aegis_linalg::{ColVec, Mat};

struct DoubleIntegrator;

impl ControlAffineSystem<2, 1> for DoubleIntegrator {
    fn drift(&self, state: &ColVec<2>) -> ColVec<2> {
        Mat {
            data: [[state.data[1][0]], [0.0]],
        }
    }

    fn actuation(&self, _: &ColVec<2>) -> Mat<2, 1> {
        Mat {
            data: [[0.0], [1.0]],
        }
    }
}

struct Coordinate(usize);

impl BarrierConstraint<2> for Coordinate {
    fn value_and_gradient(&self, state: &ColVec<2>) -> (f64, ColVec<2>) {
        let mut gradient = Mat { data: [[0.0]; 2] };
        gradient.data[self.0][0] = 1.0;
        (state.data[self.0][0], gradient)
    }
}

#[test]
fn double_integrator_row_matches_direct_derivatives() {
    let state = Mat {
        data: [[2.0], [-3.0]],
    };
    let h = evaluate_lie(&DoubleIntegrator, &Coordinate(0), &state).unwrap();
    let dh = evaluate_lie(&DoubleIntegrator, &Coordinate(1), &state).unwrap();
    assert_eq!(h.control.data, [[0.0]]);

    let gain = ExponentialGain::<3>::from_poles(&[-2.0, -3.0]).unwrap();
    let row = gain
        .row(&[h.value, h.drift], dh.drift, &[h.control, dh.control])
        .unwrap();
    for acceleration in [2.0, 3.0, 4.0] {
        let [[position], [velocity]] = state.data;
        let direct = acceleration + 5.0 * velocity + 6.0 * position;
        assert_eq!(row.a.data[0][0] * acceleration <= row.b, direct >= 0.0);
    }
}

#[test]
fn rejects_relative_degree_mismatches() {
    use aegis_cbf::ecbf::ExponentialRowError::*;

    let gain = ExponentialGain::<3>::from_poles(&[-2.0, -3.0]).unwrap();
    let zero = Mat { data: [[0.0]] };
    let input = Mat { data: [[1.0]] };
    let drift_chain = [2.0, -3.0];
    assert_eq!(
        gain.row(&drift_chain[..1], 0.0, &[zero, input]),
        Err(DegreeMismatch)
    );
    assert_eq!(gain.row(&drift_chain, 0.0, &[input]), Err(DegreeMismatch));
    assert_eq!(
        gain.row(&drift_chain, 0.0, &[input, input]),
        Err(EarlyControl { order: 1 })
    );
    assert_eq!(
        gain.row(&[2.0, 0.0], 0.0, &[zero, zero]),
        Err(NoControlAuthority)
    );
}

#[test]
fn rejects_invalid_poles_and_exhausted_capacity() {
    use aegis_cbf::ecbf::ExponentialGainError::*;
    use aegis_cbf::poles::PoleError::*;

    assert_eq!(
        ExponentialGain::<3>::from_poles(&[-2.0]),
        Err(DegreeTooSmall)
    );
    assert_eq!(
        ExponentialGain::<2>::from_poles(&[-2.0, -3.0]),
        Err(Polynomial(InsufficientCapacity))
    );
    for (pole, error) in [
        (f64::NAN, NonFinitePole),
        (0.0, UnstablePole),
        (1.0, UnstablePole),
    ] {
        assert_eq!(
            ExponentialGain::<3>::from_poles(&[-2.0, pole]),
            Err(Polynomial(error))
        );
    }
}

#[test]
fn rejects_nonfinite_and_unrepresentable_rows() {
    use aegis_cbf::ecbf::ExponentialRowError::*;

    let gain = ExponentialGain::<3>::from_poles(&[-2.0, -3.0]).unwrap();
    let zero = Mat { data: [[0.0]] };
    let input = Mat { data: [[1.0]] };
    let tiny = Mat {
        data: [[f64::from_bits(1)]],
    };
    assert_eq!(
        gain.row(&[f64::NAN, 0.0], 0.0, &[zero, input]),
        Err(NonFiniteDerivative)
    );
    assert_eq!(
        gain.row(
            &[0.0, 0.0],
            0.0,
            &[
                zero,
                Mat {
                    data: [[f64::INFINITY]]
                }
            ]
        ),
        Err(NonFiniteDerivative)
    );
    assert_eq!(
        gain.row(&[f64::MAX, 0.0], 0.0, &[zero, input]),
        Err(NonFiniteBound)
    );
    assert_eq!(
        gain.row(&[0.0, 0.0], 1.0, &[zero, tiny]),
        Err(UnrepresentableRow)
    );
}
