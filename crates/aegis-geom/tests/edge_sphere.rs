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

#[test]
fn sphere_near_a_box_edge_resolves_at_a_gap_of_0_01() {
    let sphere = Sphere {
        center: vec3(0.746, 1.328, 0.1),
        radius: 0.4,
    };
    let outcome = gjk_distance(&sphere, &cube(), 64);
    let Ok(GjkOutcome::Separated { distance, .. }) = outcome else {
        panic!("expected separation, got {outcome:?}");
    };
    assert!((distance - 0.01).abs() < 1e-7, "distance {distance}");
}
