//! Unit shapes at a small gap, translated far from the origin (#301).

use aegis_geom::{gjk_distance, GjkOutcome, OrientedBox, Sphere, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};

const OFFSET: f64 = 1e5;
const GAP: f64 = 0.001;

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn unit_box(offset: f64) -> OrientedBox {
    OrientedBox {
        center: vec3(offset, offset, offset),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

fn shift(center: ColVec<3>, offset: f64) -> ColVec<3> {
    Mat {
        data: center.data.map(|[value]| [value + offset]),
    }
}

fn query<R: SupportWitnessMap>(other: &R, offset: f64) -> GjkOutcome {
    gjk_distance(&unit_box(offset), other, 64).unwrap()
}

/// First failing pair of the sweep below: case 1542.
#[test]
fn sphere_near_a_box_corner_resolves_far_from_the_origin() {
    let mut ball = Sphere {
        center: vec3(
            0.578_033_796_842_789_9,
            1.309_278_325_656_663_9,
            -1.083_935_200_318_516_8,
        ),
        radius: 1.0,
    };
    let near = query(&ball, 0.0);
    let GjkOutcome::Separated { distance, .. } = near else {
        panic!("expected separation at the origin, got {near:?}");
    };
    ball.center = shift(ball.center, OFFSET);
    let far = query(&ball, OFFSET);
    let GjkOutcome::Separated {
        distance: moved, ..
    } = far
    else {
        panic!("expected separation at the offset, got {far:?}");
    };
    assert!((moved - distance).abs() < 1e-9, "{moved} != {distance}");
}
