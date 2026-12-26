//! A positive gap stays apart from contact and penetration at a face.

use aegis_geom::{gjk_distance_with_touching, GjkOutcome, OrientedBox, Sphere, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};

const TOUCHING: f64 = 1e-6;
const MAX_ITER: usize = 128;
const RADIUS: f64 = 0.5;
const HALF: f64 = 1.0;

fn column(p: [f64; 3]) -> ColVec<3> {
    Mat {
        data: p.map(|value| [value]),
    }
}

/// Box with its top face at z = 1, a sphere above it, and their signed gap.
fn pair(offset: f64) -> (OrientedBox, Sphere, f64) {
    let plane = OrientedBox {
        center: column([0.0; 3]),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [HALF; 3],
    };
    let height = HALF + RADIUS + offset;
    let ball = Sphere {
        center: column([0.25, -0.125, height]),
        radius: RADIUS,
    };
    (plane, ball, height - RADIUS - HALF)
}

fn query(left: &impl SupportWitnessMap, right: &impl SupportWitnessMap) -> GjkOutcome {
    gjk_distance_with_touching(left, right, MAX_ITER, TOUCHING).unwrap()
}

#[test]
fn a_gap_above_the_threshold_is_separated_by_that_gap() {
    for offset in [0.25, 1e-3] {
        let (plane, ball, gap) = pair(offset);
        let outcome = query(&plane, &ball);
        let GjkOutcome::Separated { distance, .. } = outcome else {
            panic!("offset {offset}: got {outcome:?}");
        };
        assert!((distance - gap).abs() < 1e-9, "offset {offset}: {distance}");
    }
}
