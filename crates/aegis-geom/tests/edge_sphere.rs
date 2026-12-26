//! Spheres nearest to a box edge, at small gaps (#377).

use aegis_geom::{gjk_distance, GjkOutcome, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn cube() -> OrientedBox {
    OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5, 1.0, 0.75],
    }
}

fn ball(x: f64, y: f64) -> Sphere {
    Sphere {
        center: vec3(x, y, 0.1),
        radius: 0.4,
    }
}

fn assert_near(actual: ColVec<3>, expected: ColVec<3>) {
    for ([a], [e]) in actual.data.iter().zip(expected.data.iter()) {
        assert!((a - e).abs() < 1e-5, "{actual:?} != {expected:?}");
    }
}

/// Checks both argument orders against the exact distance and witnesses.
fn check_edge_pair(sphere: Sphere, gap: f64, on_sphere: ColVec<3>) {
    let on_box = vec3(0.5, 1.0, 0.1);
    let orders = [
        (gjk_distance(&sphere, &cube(), 64), on_sphere, on_box),
        (gjk_distance(&cube(), &sphere, 64), on_box, on_sphere),
    ];
    for (outcome, first, second) in orders {
        let Ok(GjkOutcome::Separated {
            distance,
            left,
            right,
        }) = outcome
        else {
            panic!("expected separation at gap {gap}, got {outcome:?}");
        };
        assert!((distance - gap).abs() < 1e-7, "distance {distance}");
        assert_near(left, first);
        assert_near(right, second);
    }
}

#[test]
fn sphere_near_a_box_edge_resolves_at_a_gap_of_0_01() {
    check_edge_pair(ball(0.746, 1.328), 0.01, vec3(0.506, 1.008, 0.1));
}

#[test]
fn sphere_near_a_box_edge_resolves_at_a_gap_of_0_1() {
    check_edge_pair(ball(0.8, 1.4), 0.1, vec3(0.56, 1.08, 0.1));
}

#[test]
fn sphere_overlapping_a_box_edge_is_never_separated() {
    for depth in [1e-1, 1e-2, 1e-4, 1e-6, 1e-8] {
        let reach = 0.4 - depth;
        let sphere = ball(0.5 + 0.6 * reach, 1.0 + 0.8 * reach);
        for outcome in [
            gjk_distance(&sphere, &cube(), 64),
            gjk_distance(&cube(), &sphere, 64),
        ] {
            assert!(
                !matches!(outcome, Ok(GjkOutcome::Separated { .. })),
                "depth {depth}: {outcome:?}"
            );
        }
    }
}

#[test]
fn sphere_near_a_box_corner_resolves_with_128_iterations() {
    let sphere = Sphere {
        center: vec3(0.7972409759811016, 1.0297240975981101, 1.0175168783829913),
        radius: 0.4,
    };
    for outcome in [
        gjk_distance(&sphere, &cube(), 128),
        gjk_distance(&cube(), &sphere, 128),
    ] {
        let Ok(GjkOutcome::Separated { distance, .. }) = outcome else {
            panic!("expected separation, got {outcome:?}");
        };
        assert!((distance - 0.001).abs() < 1e-9, "distance {distance}");
    }
}
