use aegis_geom::{sphere_distance, GjkOutcome, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

fn vec3(data: [f64; 3]) -> ColVec<3> {
    Mat {
        data: data.map(|value| [value]),
    }
}

fn cube(half: f64) -> OrientedBox {
    OrientedBox {
        center: vec3([0.0; 3]),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [half; 3],
    }
}

fn close(actual: ColVec<3>, expected: [f64; 3], tolerance: f64) {
    for ([value], exact) in actual.data.iter().zip(expected) {
        assert!((value - exact).abs() <= tolerance, "{actual:?}");
    }
}

#[test]
fn edge_end_placement_is_separated_with_witnesses_on_both_shapes() {
    let center = vec3([1.25, 1.5, 0.5]);
    let sphere = Sphere {
        center,
        radius: 1.0,
    };
    let outcome = sphere_distance(&sphere, &cube(0.5), 64, 1e-9).unwrap();
    let GjkOutcome::Separated {
        distance,
        left,
        right,
    } = outcome
    else {
        panic!("expected a separated pair: {outcome:?}");
    };
    assert!((distance - 0.25).abs() <= 1e-12, "{distance}");
    close(left, [0.65, 0.7, 0.5], 1e-12);
    close(right, [0.5; 3], 1e-12);
}
