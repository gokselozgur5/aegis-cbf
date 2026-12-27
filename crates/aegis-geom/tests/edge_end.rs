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
fn both_orders(center: [f64; 3], max_iter: usize) -> [GjkOutcome; 2] {
    let (cube, ball) = (unit_box(), unit_sphere(center));
    [
        gjk_distance(&cube, &ball, max_iter).unwrap(),
        gjk_distance(&ball, &cube, max_iter).unwrap(),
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
    for max_iter in [64, 1000] {
        for outcome in both_orders([1.25, 1.5, 0.5], max_iter) {
            assert_eq!(outcome, GjkOutcome::Unresolved(GjkStop::IterationLimit));
        }
    }
    for outcome in both_orders([1.25, 1.5, 0.25], 64) {
        assert_separated(outcome, 0.25, 1e-9);
    }
}

#[test]
fn sphere_level_with_the_lower_face_next_to_an_edge_is_separated() {
    for outcome in both_orders([1.25, 1.5, -0.5], 64) {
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
    for max_iter in [64, 1000] {
        for outcome in both_orders([0.0, 2.5, 0.0], max_iter) {
            assert_eq!(outcome, GjkOutcome::Unresolved(GjkStop::IterationLimit));
        }
    }
    for outcome in both_orders([2.5, 0.0, 0.0], 64) {
        assert_separated(outcome, 1.0, 1e-12);
    }
}

/// Results without a distance per argument order, over 400 gaps along `axis`.
fn not_separated(axis: usize) -> [usize; 2] {
    let mut count = [0; 2];
    for i in 1..=400 {
        let gap = f64::from(i) / 100.0;
        let mut center = [0.0; 3];
        center[axis] = 1.5 + gap;
        for (order, outcome) in both_orders(center, 64).into_iter().enumerate() {
            if let GjkOutcome::Separated { distance, .. } = outcome {
                assert!((distance - gap).abs() < 1e-9, "gap {gap}: {distance}");
            } else {
                count[order] += 1;
            }
        }
    }
    count
}

// Guards the doc sentence of `GjkOutcome::Unresolved`: "over the face at
// y = 0.5 it did so at about 45 percent of 400 gaps from 0.01 to 4, and over
// the face at x = 0.5 at none." Update both together.
#[test]
fn share_of_centered_placements_matches_the_doc() {
    let (over_y, over_x) = (not_separated(1), not_separated(0));
    println!("not separated of 400: over y {over_y:?}, over x {over_x:?}");
    assert!(over_y.iter().all(|c| (140..=220).contains(c)), "{over_y:?}");
    assert_eq!(over_x, [0, 0]);
}

/// Results without a distance per argument order, over 999 positions at `gap`
/// from the end of the edge at x = y = 0.5, on the face plane z = `level`.
fn edge_end_counts(gap: f64, level: f64) -> [usize; 2] {
    let mut count = [0; 2];
    for i in 1..=999 {
        let t = f64::from(i) / 1000.0 * std::f64::consts::FRAC_PI_2;
        let (sin, cos) = t.sin_cos();
        let center = [0.5 + (1.0 + gap) * cos, 0.5 + (1.0 + gap) * sin, level];
        for (order, outcome) in both_orders(center, 64).into_iter().enumerate() {
            if let GjkOutcome::Separated { distance, .. } = outcome {
                assert!((distance - gap).abs() < 1e-8, "gap {gap}: {distance}");
            } else {
                count[order] += 1;
            }
        }
    }
    count
}

// Guards the doc sentence of `GjkOutcome::Unresolved`: "A unit sphere nearest
// to an edge of an axis aligned unit box ends here for most positions at each
// of the gaps 0.5, 0.25, 0.1, 0.01 and 0.001 when its center lies on the plane
// of the box face at z = 0.5, so that the nearest point is the end of the
// edge." Update both together.
#[test]
fn share_of_edge_end_placements_matches_the_doc() {
    for gap in [0.5, 0.25, 0.1, 0.01, 0.001] {
        let count = edge_end_counts(gap, 0.5);
        println!("not separated of 999 at gap {gap}: {count:?}");
        assert!(count.iter().all(|&c| c >= 600), "gap {gap}: {count:?}");
    }
}

// Guards the doc sentence of `GjkOutcome::Unresolved`: "On the plane of the
// face at z = -0.5 it ended here at none of 999 positions per gap." Update both
// together.
#[test]
fn edge_end_placements_all_resolve_on_the_lower_face_plane() {
    for gap in [0.5, 0.25, 0.1, 0.01, 0.001] {
        assert_eq!(edge_end_counts(gap, -0.5), [0, 0], "gap {gap}");
    }
}

// Guards the doc sentence of `GjkOutcome::Unresolved`: "At a gap of 1e-5 it
// ended here at under a tenth of the positions." Update both together.
#[test]
fn edge_end_placements_mostly_resolve_at_a_gap_of_1e_5() {
    let count = edge_end_counts(1e-5, 0.5);
    println!("not separated of 999 at gap 1e-5: {count:?}");
    assert!(count.iter().all(|&c| c <= 99), "{count:?}");
    assert_eq!(edge_end_counts(1e-5, -0.5), [0, 0]);
}
