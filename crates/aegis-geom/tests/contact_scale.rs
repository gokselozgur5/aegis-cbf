use aegis_geom::{gjk_distance, GjkOutcome, GjkStop, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

/// Lengths in the second unit per length in the first.
const SCALE: f64 = 1000.0;

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

/// Unit box against a unit sphere, with every length in the given unit.
fn query(center_x: f64, unit: f64) -> GjkOutcome {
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
    gjk_distance(&cube, &ball, 64).unwrap()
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
fn small_gaps_change_class_with_the_unit() {
    // Decreasing gaps in the first unit. The last one is exact contact.
    let gaps = [
        1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9, 1e-10, 1e-11, 1e-12, 1e-13, 1e-14, 1e-15, 0.0,
    ];
    let class = |outcome| match outcome {
        GjkOutcome::Separated { .. } => (0, None),
        GjkOutcome::Touching { .. } => (1, None),
        GjkOutcome::Unresolved(stop) => (2, Some(stop)),
    };
    let mut changed = [None; 2];
    for gap in gaps {
        let (first, second) = (query(1.5 + gap, 1.0), query(1.5 + gap, SCALE));
        if class(first) != class(second) {
            changed = [changed[1], Some((gap, first, second))];
        }
    }
    let [Some(positive), Some(contact)] = changed else {
        panic!("expected two changed gaps, got {changed:?}");
    };

    // Exact contact. The touching threshold is an absolute 1e-9 length. The
    // distance estimate stays below it in the first unit and at or above
    // 5.4e-9 in the second, where no iteration accepts it.
    assert_eq!(contact.0, 0.0);
    assert!(matches!(contact.1, GjkOutcome::Touching { .. }));
    assert_eq!(contact.2, GjkOutcome::Unresolved(GjkStop::IterationLimit));

    // The scaled gap itself is just below 1e-9. The support points on the
    // sphere lie slightly off the contact axis, so the estimate is 1.0045e-9
    // and misses the threshold before a support point repeats.
    assert_eq!(positive.0, 1e-12);
    assert!((1.5 + positive.0) * SCALE - 1500.0 < 1e-9);
    assert!(matches!(positive.1, GjkOutcome::Touching { .. }));
    assert_eq!(
        positive.2,
        GjkOutcome::Unresolved(GjkStop::DuplicateSupport)
    );
}
