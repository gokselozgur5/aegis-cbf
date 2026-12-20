use aegis_cbf::affine::{evaluate_barrier, BarrierConstraint};
use aegis_linalg::{ColVec, Mat};

const SAMPLE_X: f64 = 0.5;
const SAMPLE_Y: f64 = 0.25;

struct Disk;

impl BarrierConstraint<2> for Disk {
    fn value_and_gradient(&self, state: &ColVec<2>) -> (f64, ColVec<2>) {
        let [[x], [y]] = state.data;
        (
            independent_value(x, y),
            Mat {
                data: [[-2.0 * x], [-2.0 * y]],
            },
        )
    }
}

fn independent_value(x: f64, y: f64) -> f64 {
    1.0 - x * x - y * y
}

fn sample() -> ColVec<2> {
    Mat {
        data: [[SAMPLE_X], [SAMPLE_Y]],
    }
}

#[test]
fn curved_disk_matches_the_independent_value() {
    let origin = sample();
    let (value, gradient) = evaluate_barrier(&Disk, &origin).unwrap();
    assert_eq!(value, independent_value(SAMPLE_X, SAMPLE_Y));
    assert_eq!(gradient.data, [[-1.0], [-0.5]]);
}
