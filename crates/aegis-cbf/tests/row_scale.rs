use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::alpha::BarrierGain;
use aegis_cbf::ecbf::ExponentialGain;
use aegis_cbf::lie::{first_order_row, first_order_row_scaled, first_order_row_with_gain_scaled};
use aegis_linalg::{ColVec, Mat};

// Powers of two, so every scaled input is exact.
const FACTORS: [f64; 3] = [1.0, 4.0, 0.25];
const INPUT: [f64; 2] = [1.0, -0.5];

struct Scaled(f64);

impl ControlAffineSystem<1, 2> for Scaled {
    fn drift(&self, _: &ColVec<1>) -> ColVec<1> {
        Mat {
            data: [[9.0 * self.0]],
        }
    }

    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 2> {
        Mat {
            data: [[3.0 * self.0, 4.0 * self.0]],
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
fn first_order_scale_returns_the_residual_to_original_units() {
    let gain = BarrierGain::linear(1.0).unwrap();
    for f in FACTORS {
        let (system, state) = (Scaled(f), Mat { data: [[f]] });
        let (row, scale) = first_order_row_scaled(&system, &Position, &state, |h| h)
            .unwrap()
            .unwrap();
        let [a] = row.a.data;
        assert_eq!((a, row.b, scale), ([-0.75, -1.0], 2.5, 4.0 * f));
        assert_eq!(scale * 0.5, 2.0 * f);
        let residual = row.b - (a[0] * INPUT[0] + a[1] * INPUT[1]);
        let original = 10.0 * f + 3.0 * f * INPUT[0] + 4.0 * f * INPUT[1];
        assert_eq!(scale * residual, original);
        let plain = first_order_row(&system, &Position, &state, |h| h);
        assert_eq!(plain, Ok(Some(row)));
        let gained = first_order_row_with_gain_scaled(&system, &Position, &state, gain);
        assert_eq!(gained, Ok(Some((row, scale))));
    }
}

#[test]
fn exponential_scale_returns_the_residual_to_original_units() {
    let gain = ExponentialGain::<3>::from_poles(&[-2.0, -3.0]).unwrap();
    for f in FACTORS {
        let control = [
            Mat { data: [[0.0; 2]] },
            Mat {
                data: [[3.0 * f, 4.0 * f]],
            },
        ];
        // The bound is 4f + 6h with h = f, which is 10f.
        let (row, scale) = gain.scaled_row(&[f, 0.0], 4.0 * f, &control).unwrap();
        let [a] = row.a.data;
        assert_eq!((a, row.b, scale), ([-0.75, -1.0], 2.5, 4.0 * f));
        assert_eq!(scale * 0.5, 2.0 * f);
        let residual = row.b - (a[0] * INPUT[0] + a[1] * INPUT[1]);
        let original = 10.0 * f + 3.0 * f * INPUT[0] + 4.0 * f * INPUT[1];
        assert_eq!(scale * residual, original);
        assert_eq!(gain.row(&[f, 0.0], 4.0 * f, &control), Ok(row));
    }
}
