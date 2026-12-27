//! Aligned sphere placements that the doc comment of `GjkOutcome::Unresolved`
//! names. These tests pin current behavior and fail once #332 makes the pairs
//! resolve, which is the signal to shorten the doc sentences.

use aegis_geom::{
    gjk_distance, gjk_distance_bound, DistanceBound, GjkOutcome, GjkStop, OrientedBox, Sphere,
};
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

fn assert_separated(outcome: GjkOutcome, exact: f64, tolerance: f64) {
    let GjkOutcome::Separated { distance, .. } = outcome else {
        panic!("expected a separated pair: {outcome:?}");
    };
    assert!((distance - exact).abs() < tolerance, "{distance}");
}

#[test]
fn sphere_level_with_a_face_next_to_an_edge_is_unresolved() {
    for outcome in both_orders([1.25, 1.5, 0.5]) {
        assert_eq!(outcome, GjkOutcome::Unresolved(GjkStop::IterationLimit));
    }
    for outcome in both_orders([1.25, 1.5, 0.25]) {
        assert_separated(outcome, 0.25, 1e-9);
    }
}

#[test]
fn bound_stays_tight_for_both_aligned_placements() {
    for (center, exact) in [([1.25, 1.5, 0.5], 0.25), ([0.0, 2.5, 0.0], 1.0)] {
        let (cube, ball) = (unit_box(), unit_sphere(center));
        for bound in [
            gjk_distance_bound(&cube, &ball, 64).unwrap(),
            gjk_distance_bound(&ball, &cube, 64).unwrap(),
        ] {
            assert!(matches!(bound, DistanceBound::Separated { .. }));
            assert!(bound.lower() <= exact, "{bound:?}");
            assert!(exact <= bound.upper(), "{bound:?}");
            assert!(bound.upper() - bound.lower() <= 1e-8, "{bound:?}");
        }
    }
}

#[test]
fn sphere_centered_over_the_y_face_is_unresolved_but_not_over_x() {
    for outcome in both_orders([0.0, 2.5, 0.0]) {
        assert_eq!(outcome, GjkOutcome::Unresolved(GjkStop::IterationLimit));
    }
    for outcome in both_orders([2.5, 0.0, 0.0]) {
        assert_separated(outcome, 1.0, 1e-12);
    }
}
