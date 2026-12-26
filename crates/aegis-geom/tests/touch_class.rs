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

/// Outcomes with the box on the left, then with the arguments swapped, each
/// with the z component of the normal expected from left to right.
fn both_orders(offset: f64) -> ([(GjkOutcome, f64); 2], f64) {
    let (plane, ball, gap) = pair(offset);
    let outcomes = [(query(&plane, &ball), 1.0), (query(&ball, &plane), -1.0)];
    (outcomes, gap)
}

#[test]
fn a_gap_above_the_threshold_is_measured_in_both_orders() {
    for offset in [0.25, 1e-3] {
        let (outcomes, gap) = both_orders(offset);
        for (outcome, up) in outcomes {
            let GjkOutcome::Separated {
                distance,
                left,
                right,
            } = outcome
            else {
                panic!("offset {offset} up {up}: got {outcome:?}");
            };
            assert!((distance - gap).abs() < 1e-9, "offset {offset}: {distance}");
            for (axis, expected) in [0.0, 0.0, up].into_iter().enumerate() {
                let normal = (right.data[axis][0] - left.data[axis][0]) / distance;
                assert!(
                    (normal - expected).abs() < 1e-9,
                    "offset {offset} up {up} axis {axis}: {normal}"
                );
            }
        }
    }
}

#[test]
fn contact_and_shallow_overlap_are_never_separated() {
    // The first gap is positive but below the threshold.
    for offset in [1e-7, 0.0, -1e-7] {
        for (outcome, up) in both_orders(offset).0 {
            // Neither variant carries a distance, so none is read from it.
            assert!(
                matches!(
                    outcome,
                    GjkOutcome::Touching { .. } | GjkOutcome::Unresolved(_)
                ),
                "offset {offset} up {up}: {outcome:?}"
            );
        }
    }
}

#[test]
fn overlap_far_above_the_threshold_is_touching() {
    for offset in [-1e-3, -0.25] {
        for (outcome, up) in both_orders(offset).0 {
            assert!(
                matches!(outcome, GjkOutcome::Touching { .. }),
                "offset {offset} up {up}: {outcome:?}"
            );
        }
    }
}
