//! Aligned sphere placements that the doc comment of `GjkOutcome::Unresolved`
//! names. These tests pin current behavior and fail once #332 makes the pairs
//! resolve, which is the signal to shorten the doc sentences.

use aegis_geom::{gjk_distance, GjkOutcome, GjkStop, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn unit_box() -> OrientedBox {
    OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

fn unit_sphere(center: [f64; 3]) -> Sphere {
    let [x, y, z] = center;
    Sphere {
        center: vec3(x, y, z),
        radius: 1.0,
    }
}

/// Outcomes with the box first and with the sphere first.
fn both_orders(center: [f64; 3]) -> [GjkOutcome; 2] {
    let (cube, ball) = (unit_box(), unit_sphere(center));
    [
        gjk_distance(&cube, &ball, 64).unwrap(),
        gjk_distance(&ball, &cube, 64).unwrap(),
    ]
}

#[test]
fn sphere_level_with_a_face_next_to_an_edge_is_unresolved() {
    for outcome in both_orders([1.25, 1.5, 0.5]) {
        assert_eq!(outcome, GjkOutcome::Unresolved(GjkStop::IterationLimit));
    }
}
