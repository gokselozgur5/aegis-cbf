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
fn smallest_decade_gap_that_changes_class_is_1e_12() {
    let mut smallest = None;
    // Gaps from 1e-4 down to 1e-15, one per decade, in the first unit.
    // The extra last step is exact contact.
    let mut divisor = 1e4;
    for exponent in 4..=16 {
        let gap = if exponent == 16 { 0.0 } else { 1.0 / divisor };
        let center_x = 1.5 + gap;
        let (first, second) = (query(center_x, 1.0), query(center_x, SCALE));
        let class = |outcome| match outcome {
            GjkOutcome::Separated { .. } => (0, None),
            GjkOutcome::Touching { .. } => (1, None),
            GjkOutcome::Unresolved(stop) => (2, Some(stop)),
        };
        if class(first) != class(second) {
            smallest = Some((exponent, first, second));
        }
        divisor *= 10.0;
    }
    let (exponent, first, second) = smallest.expect("no gap changed class");
    assert_eq!(exponent, 12);
    // The touching threshold is an absolute 1e-9 length. The gap of 1e-12 is
    // below it in the first unit.
    assert!(matches!(first, GjkOutcome::Touching { .. }), "{first:?}");
    // The same gap rounds to just above 1e-9 in the second unit, so the query
    // goes on and stops on a repeated support point of the curved shape.
    assert_eq!(second, GjkOutcome::Unresolved(GjkStop::DuplicateSupport));
}
