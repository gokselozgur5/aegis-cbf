use aegis_geom::{
    gjk_distance, gjk_distance_with_touching, GjkOutcome, GjkStop, OrientedBox, Sphere,
};
use aegis_linalg::{ColVec, Mat};

/// Lengths in the second unit per length in the first.
const SCALE: f64 = 1000.0;

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

/// Unit box against a unit sphere, with every length in the given unit.
fn pair(center_x: f64, unit: f64) -> (OrientedBox, Sphere) {
    let cube = OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5 * unit; 3],
    };
    let ball = Sphere {
        center: vec3(center_x * unit, 0.0, 0.0),
        radius: unit,
    };
    (cube, ball)
}

/// Query with the touching threshold converted to the same unit.
fn query(center_x: f64, unit: f64) -> GjkOutcome {
    let (cube, ball) = pair(center_x, unit);
    gjk_distance_with_touching(&cube, &ball, 64, 1e-9 * unit).unwrap()
}

/// Distance in the first unit and the dimensionless normal.
fn separation(unit: f64) -> (f64, [f64; 3]) {
    let outcome = query(2.5, unit);
    let GjkOutcome::Separated {
        distance,
        left,
        right,
    } = outcome
    else {
        panic!("unit {unit}: expected separation, got {outcome:?}");
    };
    let normal = core::array::from_fn(|i| (right.data[i][0] - left.data[i][0]) / distance);
    (distance / unit, normal)
}

#[test]
fn separation_is_the_same_in_both_units() {
    let (distance, normal) = separation(1.0);
    let (converted, scaled_normal) = separation(SCALE);
    assert!((distance - 1.0).abs() < 1e-9, "{distance}");
    assert!((converted - distance).abs() < 1e-9, "{converted}");
    for (i, expected) in [1.0, 0.0, 0.0].into_iter().enumerate() {
        assert!((normal[i] - expected).abs() < 1e-9, "{normal:?}");
        assert!(
            (scaled_normal[i] - normal[i]).abs() < 1e-9,
            "{scaled_normal:?}"
        );
    }
}

#[test]
fn small_gaps_report_touching_in_both_units_with_a_scaled_threshold() {
    // The first gap is exact contact.
    for gap in [0.0, 1e-12, 1e-11, 1e-10] {
        for unit in [1.0, SCALE] {
            let outcome = query(1.5 + gap, unit);
            assert!(
                matches!(outcome, GjkOutcome::Touching { .. }),
                "gap {gap} unit {unit}: {outcome:?}"
            );
        }
    }

    // The default threshold stays a fixed 1e-9 length.
    let (cube, ball) = pair(1.5, SCALE);
    assert_eq!(
        gjk_distance(&cube, &ball, 64),
        Ok(GjkOutcome::Unresolved(GjkStop::IterationLimit))
    );
}
