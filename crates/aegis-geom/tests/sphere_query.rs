use aegis_geom::{sphere_distance, GjkError, GjkOutcome, GjkStop};
use aegis_geom::{OrientedBox, Sphere, SupportError};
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

fn query(center: [f64; 3], radius: f64, half: f64) -> Result<GjkOutcome, GjkError> {
    let center = vec3(center);
    sphere_distance(&Sphere { center, radius }, &cube(half), 64, 1e-9)
}

#[test]
fn separated_pairs_report_the_gap_beyond_the_radius() {
    for (center, radius, gap, left, right) in [
        ([0.0, 2.5, 0.0], 1.0, 1.0, [0.0, 1.5, 0.0], [0.0, 0.5, 0.0]),
        (
            [1.25, 1.5, 0.0],
            1.24,
            0.01,
            [0.506, 0.508, 0.0],
            [0.5, 0.5, 0.0],
        ),
    ] {
        let outcome = query(center, radius, 0.5).unwrap();
        let GjkOutcome::Separated {
            distance,
            left: a,
            right: b,
        } = outcome
        else {
            panic!("expected a separated pair: {outcome:?}");
        };
        assert!((distance - gap).abs() <= 1e-12, "{distance}");
        close(a, left, 1e-12);
        close(b, right, 1e-12);
    }
}

#[test]
fn contact_and_overlap_are_touching() {
    for (center, radius, half, left, right) in [
        (
            [1.25, 1.5, 0.0],
            1.25,
            0.5,
            [0.5, 0.5, 0.0],
            [0.5, 0.5, 0.0],
        ),
        (
            [1.25, 1.5, 0.0],
            1.26,
            0.5,
            [0.494, 0.492, 0.0],
            [0.5, 0.5, 0.0],
        ),
        (
            [1250.0, 1500.0, 0.0],
            1250.0,
            500.0,
            [500.0, 500.0, 0.0],
            [500.0, 500.0, 0.0],
        ),
        ([1.5, 0.0, 0.0], 1.0, 0.5, [0.5, 0.0, 0.0], [0.5, 0.0, 0.0]),
    ] {
        let tolerance = if half > 1.0 { 1e-9 } else { 1e-12 };
        let outcome = query(center, radius, half).unwrap();
        let GjkOutcome::Touching { left: a, right: b } = outcome else {
            panic!("expected contact: {outcome:?}");
        };
        close(a, left, tolerance);
        close(b, right, tolerance);
    }
    let inside = query([0.1, 0.0, 0.0], 0.05, 0.5).unwrap();
    assert!(matches!(inside, GjkOutcome::Touching { .. }), "{inside:?}");
}

#[test]
fn iteration_limit_and_invalid_inputs_are_reported() {
    let center = [1.25, 1.5, 0.5];
    let sphere = Sphere {
        center: vec3(center),
        radius: 1.0,
    };
    let stopped = sphere_distance(&sphere, &cube(0.5), 0, 1e-9);
    assert_eq!(stopped, Ok(GjkOutcome::Unresolved(GjkStop::IterationLimit)));
    let negative = sphere_distance(&sphere, &cube(0.5), 64, -1.0);
    assert_eq!(negative, Err(GjkError::InvalidTouching));
    let refused = |error| Err(GjkError::Support(error));
    assert_eq!(query(center, -1.0, 0.5), refused(SupportError::EmptyShape));
    let non_finite = refused(SupportError::NonFiniteInput);
    assert_eq!(query(center, f64::NAN, 0.5), non_finite);
    assert_eq!(query([f64::NAN, 0.0, 0.0], -1.0, 0.5), non_finite);
}

#[test]
fn overlap_with_the_center_close_to_a_face_is_touching() {
    for (center, radius) in [([0.5000001, 0.1, 0.2], 1.0), ([0.50000001, 0.1, 0.2], 0.4)] {
        let outcome = query(center, radius, 0.5).unwrap();
        assert!(
            matches!(outcome, GjkOutcome::Touching { .. }),
            "{outcome:?}"
        );
    }
    let apart = query([0.5000001, 0.1, 0.2], 1e-8, 0.5);
    let unresolved = GjkOutcome::Unresolved(GjkStop::DuplicateSupport);
    assert_eq!(apart, Ok(unresolved));
}

#[test]
fn center_within_the_threshold_is_the_left_witness() {
    let sphere = Sphere {
        center: vec3([0.59, 0.0, 0.0]),
        radius: 0.05,
    };
    let outcome = sphere_distance(&sphere, &cube(0.5), 64, 0.1).unwrap();
    let GjkOutcome::Touching { left, right } = outcome else {
        panic!("expected contact: {outcome:?}");
    };
    close(left, [0.59, 0.0, 0.0], 1e-12);
    close(right, [0.5, 0.0, 0.0], 1e-12);
}

#[test]
fn contact_within_the_threshold_of_a_small_sphere_is_touching() {
    let rows = [
        ([0.5000001, 0.1, 0.2], 9.95e-8),
        ([0.5000000015, 0.1, 0.2], 9e-10),
    ];
    for (center, radius) in rows {
        let outcome = query(center, radius, 0.5).unwrap();
        assert!(
            matches!(outcome, GjkOutcome::Touching { .. }),
            "{center:?} {radius:e}: {outcome:?}"
        );
    }
    let (center, radius) = ([0.5000001, 0.1, 0.2], 9.8e-8);
    let unresolved = GjkOutcome::Unresolved(GjkStop::DuplicateSupport);
    let apart = query(center, radius, 0.5);
    assert_eq!(apart, Ok(unresolved), "{center:?} {radius:e}");
}

#[test]
fn radius_far_above_the_separation_keeps_finite_witnesses() {
    let outcome = query([0.75, 0.0, 0.0], 1e308, 0.5).unwrap();
    let GjkOutcome::Touching { left, right } = outcome else {
        panic!("expected contact: {outcome:?}");
    };
    close(right, [0.5, 0.0, 0.0], 1e-12);
    let [[x], [y], [z]] = left.data;
    assert!((x / -1e308 - 1.0).abs() <= 1e-12, "{left:?}");
    assert!(y.abs() <= 1e296 && z.abs() <= 1e296, "{left:?}");
}

#[test]
fn overflowing_left_witness_is_a_non_finite_result() {
    let outcome = query([1.3, 0.2, 0.0], f64::MAX, 0.5);
    let error = GjkError::Support(SupportError::NonFiniteResult);
    assert_eq!(outcome, Err(error));
}
