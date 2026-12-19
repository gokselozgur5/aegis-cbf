use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::alpha::{BarrierGain, GainError};
use aegis_cbf::lie::{first_order_row_with_gain, BarrierRow, GainRowError, LieError};
use aegis_linalg::{ColVec, Mat};

struct Scalar {
    drift: f64,
}

impl ControlAffineSystem<1, 1> for Scalar {
    fn drift(&self, _: &ColVec<1>) -> ColVec<1> {
        Mat {
            data: [[self.drift]],
        }
    }

    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 1> {
        Mat { data: [[2.0]] }
    }
}

impl BarrierConstraint<1> for Scalar {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        (state.data[0][0], Mat { data: [[1.0]] })
    }
}

#[test]
fn linear_and_cubic_gains_match_analytic_rows() {
    let model = Scalar { drift: 4.0 };
    let linear = BarrierGain::linear(2.0).unwrap();
    let cubic = BarrierGain::cubic(2.0).unwrap();
    let cases = [
        (linear, [-4.0, -2.0, 0.0, 2.0, 4.0]),
        (cubic, [-16.0, -2.0, 0.0, 2.0, 16.0]),
    ];

    for (gain, expected) in cases {
        for (h, alpha) in [-2.0, -1.0, 0.0, 1.0, 2.0].into_iter().zip(expected) {
            assert_eq!(gain.evaluate(h), Ok(alpha));
            let state = Mat { data: [[h]] };
            let row = first_order_row_with_gain(&model, &model, &state, gain)
                .unwrap()
                .unwrap();
            assert_eq!(row.a.data, [[-1.0]]);
            assert_eq!(row.b, (4.0 + alpha) / 2.0);
        }
    }
}

#[test]
fn rejects_invalid_coefficients_and_unrepresentable_evaluations() {
    for construct in [BarrierGain::linear, BarrierGain::cubic] {
        for invalid in [-1.0, -0.0, 0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(construct(invalid), Err(GainError::InvalidCoefficient));
        }
        let gain = construct(0.5).unwrap();
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(gain.evaluate(invalid), Err(GainError::NonFiniteInput));
        }
        assert_eq!(gain.evaluate(-0.0).unwrap().to_bits(), (-0.0_f64).to_bits());
        assert_eq!(
            gain.evaluate(-f64::from_bits(1)),
            Err(GainError::UnrepresentableResult)
        );
    }
}

#[test]
fn rejected_gain_or_bound_leaves_destination_unchanged() {
    let model = Scalar { drift: f64::MAX };
    let state = Mat { data: [[2.0]] };
    let sentinel = Some(BarrierRow {
        a: Mat { data: [[7.0]] },
        b: 11.0,
    });
    let cases = [
        (
            BarrierGain::linear(-1.0),
            GainRowError::Gain(GainError::InvalidCoefficient),
        ),
        (
            BarrierGain::cubic(f64::MAX),
            GainRowError::Gain(GainError::UnrepresentableResult),
        ),
        (
            BarrierGain::linear(f64::MAX / 2.0),
            GainRowError::Lie(LieError::NonFiniteBound),
        ),
    ];

    for (gain, expected) in cases {
        let mut destination = sentinel;
        let result = (|| {
            let gain = gain.map_err(GainRowError::Gain)?;
            destination = first_order_row_with_gain(&model, &model, &state, gain)?;
            Ok(())
        })();
        assert_eq!(result, Err(expected));
        assert_eq!(destination, sentinel);
    }
}
