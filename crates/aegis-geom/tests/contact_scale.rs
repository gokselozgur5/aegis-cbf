use aegis_geom::{
    gjk_distance, gjk_distance_with_touching, GjkError, GjkOutcome, GjkStop, OrientedBox, Sphere,
    SupportError, SupportWitness, SupportWitnessMap,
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

/// A shape that fails the test when the query asks it for a point.
struct Unused;

impl SupportWitnessMap for Unused {
    fn support_witness(&self, _: &ColVec<3>) -> Result<SupportWitness, SupportError> {
        panic!("support requested for a rejected threshold")
    }
}

#[test]
fn unusable_thresholds_are_rejected_before_any_support_call() {
    for touching in [-1e-9, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            gjk_distance_with_touching(&Unused, &Unused, 64, touching),
            Err(GjkError::InvalidTouching),
            "{touching}"
        );
    }
    let (cube, ball) = pair(2.5, 1.0);
    assert!(gjk_distance_with_touching(&cube, &ball, 64, 0.0).is_ok());
}

#[test]
fn overlap_is_never_separated_down_to_a_zero_threshold() {
    for unit in [1.0, SCALE] {
        let (cube, ball) = pair(1.2, unit);
        let scaled = gjk_distance_with_touching(&cube, &ball, 64, 1e-9 * unit);
        assert!(
            matches!(scaled, Ok(GjkOutcome::Touching { .. })),
            "unit {unit}: {scaled:?}"
        );
        // Zero is below the rounding error, so `Unresolved` is allowed here.
        let zero = gjk_distance_with_touching(&cube, &ball, 64, 0.0);
        assert!(
            matches!(
                zero,
                Ok(GjkOutcome::Touching { .. } | GjkOutcome::Unresolved(_))
            ),
            "unit {unit}: {zero:?}"
        );
    }
}

/// Face contacts, at or just inside contact, that stall the search below `3e-9`.
const CURVED_CONTACTS: [[f64; 3]; 3] = [
    [1.5, 0.0, 0.0],
    [1.5, 0.0513, 0.02052],
    [1.4999999999, 0.05265, 0.02106],
];

#[test]
fn face_contact_is_touching_at_3e_9_of_the_size_and_never_separated() {
    for unit in [1.0, SCALE] {
        for center in CURVED_CONTACTS {
            let (cube, mut ball) = pair(center[0], unit);
            ball.center = vec3(center[0] * unit, center[1] * unit, center[2] * unit);
            let at = |touching: f64| {
                gjk_distance_with_touching(&cube, &ball, 64, touching * unit).unwrap()
            };
            let outcome = at(3e-9);
            assert!(
                matches!(outcome, GjkOutcome::Touching { .. }),
                "unit {unit} {center:?}: {outcome:?}"
            );
            // `Unresolved` is allowed here, and so is a better solver's `Touching`.
            for touching in [1e-12, 1e-9] {
                let outcome = at(touching);
                assert!(
                    !matches!(outcome, GjkOutcome::Separated { .. }),
                    "unit {unit} {center:?} {touching}: {outcome:?}"
                );
            }
        }
    }
}

#[test]
fn edge_contact_is_touching_at_1e_5_of_the_size_and_never_separated() {
    for unit in [1.0, SCALE] {
        // Offset (0.6, 0.8) from the cube edge at (0.5, 0.5): exact contact.
        let (cube, mut ball) = pair(1.1, unit);
        ball.center = vec3(1.1 * unit, 1.3 * unit, 0.0);
        let at =
            |touching: f64| gjk_distance_with_touching(&cube, &ball, 64, touching * unit).unwrap();
        let outcome = at(1e-5);
        assert!(
            matches!(outcome, GjkOutcome::Touching { .. }),
            "unit {unit}: {outcome:?}"
        );
        // `Unresolved` is allowed here, and so is a better solver's `Touching`.
        for touching in [1e-9, 3e-9, 3e-8] {
            let outcome = at(touching);
            assert!(
                !matches!(outcome, GjkOutcome::Separated { .. }),
                "unit {unit} {touching}: {outcome:?}"
            );
        }
    }
}

#[test]
fn a_gap_of_half_the_threshold_is_touching_in_both_units() {
    for unit in [1.0, SCALE] {
        let outcome = query(1.5 + 5e-10, unit);
        assert!(
            matches!(outcome, GjkOutcome::Touching { .. }),
            "unit {unit}: {outcome:?}"
        );
    }
}

#[test]
fn sphere_on_a_box_edge_is_touching_in_both_argument_orders() {
    // Offset (0.75, 1.0) from the cube edge: the radius of 1.25 exactly.
    for unit in [1.0, SCALE] {
        let (cube, mut ball) = pair(1.25, unit);
        ball.center = vec3(1.25 * unit, 1.5 * unit, 0.0);
        ball.radius = 1.25 * unit;
        for outcome in [
            gjk_distance_with_touching(&cube, &ball, 64, 1e-9 * unit),
            gjk_distance_with_touching(&ball, &cube, 64, 1e-9 * unit),
        ] {
            assert!(
                matches!(outcome, Ok(GjkOutcome::Touching { .. })),
                "unit {unit}: {outcome:?}"
            );
        }
    }
}
