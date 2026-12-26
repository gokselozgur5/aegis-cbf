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

fn sphere(x: f64) -> Sphere {
    Sphere {
        center: vec3(x, 0.0, 0.0),
        radius: 1.0,
    }
}

fn assert_near(actual: ColVec<3>, expected: ColVec<3>, tolerance: f64) {
    for ([a], [e]) in actual.data.iter().zip(expected.data.iter()) {
        assert!((a - e).abs() < tolerance, "{actual:?} != {expected:?}");
    }
}

#[test]
fn separated_box_and_sphere_report_distance_and_witnesses() {
    let outcome = gjk_distance(&unit_box(), &sphere(2.5), 64).unwrap();
    let GjkOutcome::Separated {
        distance,
        left,
        right,
    } = outcome
    else {
        panic!("expected separation, got {outcome:?}");
    };
    assert!((distance - 1.0).abs() < 1e-9, "distance {distance}");
    assert_near(left, vec3(0.5, 0.0, 0.0), 1e-9);
    assert_near(right, vec3(1.5, 0.0, 0.0), 1e-9);
}

#[test]
fn grazing_sphere_is_touching() {
    let outcome = gjk_distance(&unit_box(), &sphere(1.5), 64).unwrap();
    let GjkOutcome::Touching { left, right } = outcome else {
        panic!("expected touching, got {outcome:?}");
    };
    assert_near(left, vec3(0.5, 0.0, 0.0), 1e-5);
    assert_near(right, left, 1e-9);
}

#[test]
fn exhausted_iteration_bound_is_unresolved() {
    for max_iter in [0, 1] {
        let outcome = gjk_distance(&unit_box(), &sphere(2.5), max_iter).unwrap();
        assert_eq!(outcome, GjkOutcome::Unresolved(GjkStop::IterationLimit));
    }
}
