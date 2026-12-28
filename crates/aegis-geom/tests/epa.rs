use aegis_geom::{epa_penetration, EpaError, EpaOutcome, EpaStop, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn cube(center: ColVec<3>) -> OrientedBox {
    OrientedBox {
        center,
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

#[test]
fn offset_boxes_give_the_separating_translation_in_both_orders() {
    let (left, right) = (cube(vec3(0.0, 0.0, 0.0)), cube(vec3(0.75, 0.25, 0.125)));
    for (a, b, x) in [(&left, &right, 1.0), (&right, &left, -1.0)] {
        let outcome = epa_penetration::<64, 124, _, _>(a, b, 64).unwrap();
        let EpaOutcome::Penetrating { depth, normal } = outcome else {
            panic!("{outcome:?}");
        };
        assert!((depth - 0.25).abs() < 1e-9, "{depth}");
        for ([got], want) in normal.data.iter().zip([x, 0.0, 0.0]) {
            assert!((got - want).abs() < 1e-9, "{normal:?}");
        }
    }
    let far = cube(vec3(1.5, 0.0, 0.0));
    let outcome = epa_penetration::<64, 124, _, _>(&left, &far, 64);
    assert_eq!(outcome, Ok(EpaOutcome::Separated));
}

fn bounds(outcome: Result<EpaOutcome, EpaError>, expected: EpaStop) {
    let Ok(EpaOutcome::Unresolved {
        stop,
        lower,
        upper,
        normal,
    }) = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(stop, expected);
    assert!(lower <= 1.0 && 1.0 <= upper, "{lower} {upper}");
    let [[x], [y], [z]] = normal.data;
    assert!((x * x + y * y + z * z - 1.0).abs() < 1e-9, "{normal:?}");
    // Support value of two unit spheres one apart along a unit normal.
    assert!((upper - (2.0 - x)).abs() < 1e-9, "{upper} {normal:?}");
}

#[test]
fn exhausted_budgets_keep_the_depth_between_the_bounds() {
    let sphere = |x| Sphere {
        center: vec3(x, 0.0, 0.0),
        radius: 1.0,
    };
    let (left, right) = (sphere(0.0), sphere(1.0));
    let outcome = epa_penetration::<64, 124, _, _>(&left, &right, 0);
    bounds(outcome, EpaStop::IterationLimit);
    let outcome = epa_penetration::<4, 4, _, _>(&left, &right, 64);
    bounds(outcome, EpaStop::Capacity);
}

#[test]
fn flat_boxes_span_no_volume() {
    let flat = |x| OrientedBox {
        half_extents: [0.5, 0.5, 0.0],
        ..cube(vec3(x, 0.0, 0.0))
    };
    let outcome = epa_penetration::<64, 124, _, _>(&flat(0.0), &flat(0.25), 64);
    assert_eq!(outcome, Ok(EpaOutcome::NoVolume));
}

#[test]
fn very_small_boxes_still_have_a_depth() {
    let tiny = |center| OrientedBox {
        half_extents: [1e-100; 3],
        ..cube(center)
    };
    let left = tiny(vec3(0.0, 0.0, 0.0));
    let right = tiny(vec3(1.5e-100, 0.5e-100, 0.25e-100));
    let outcome = epa_penetration::<64, 124, _, _>(&left, &right, 64).unwrap();
    let EpaOutcome::Penetrating { depth, normal } = outcome else {
        panic!("{outcome:?}");
    };
    assert!((depth - 5e-101).abs() < 1e-110, "{depth}");
    for ([got], want) in normal.data.iter().zip([1.0, 0.0, 0.0]) {
        assert!((got - want).abs() < 1e-9, "{normal:?}");
    }
}

#[test]
fn curved_pairs_end_either_penetrating_or_out_of_vertices() {
    let sphere = |center, radius| Sphere { center, radius };
    let big = sphere(vec3(0.0, 0.0, 0.0), 0.5);
    let small = sphere(vec3(0.0, 0.5, 0.5), 0.25);
    let outcome = epa_penetration::<64, 124, _, _>(&big, &small, 64).unwrap();
    let EpaOutcome::Penetrating { depth, .. } = outcome else {
        panic!("{outcome:?}");
    };
    assert!((depth - (0.75 - 0.5_f64.sqrt())).abs() < 1e-9, "{depth}");
    let unit = |x| sphere(vec3(x, 0.0, 0.0), 1.0);
    let outcome = epa_penetration::<64, 124, _, _>(&unit(0.0), &unit(1.0), 64);
    bounds(outcome, EpaStop::Capacity);
}

#[test]
fn tiny_boxes_below_the_squared_range_are_judged_by_their_gap() {
    let tiny = |center| OrientedBox {
        half_extents: [1e-200; 3],
        ..cube(center)
    };
    let left = tiny(vec3(0.0, 0.0, 0.0));
    let apart = tiny(vec3(2.5e-200, 0.5e-200, 0.25e-200));
    let outcome = epa_penetration::<64, 124, _, _>(&left, &apart, 64);
    assert_eq!(outcome, Ok(EpaOutcome::Separated));
    let over = tiny(vec3(1.5e-200, 0.5e-200, 0.25e-200));
    let outcome = epa_penetration::<64, 124, _, _>(&left, &over, 64).unwrap();
    let EpaOutcome::Penetrating { depth, normal } = outcome else {
        panic!("{outcome:?}");
    };
    assert!((depth - 5e-201).abs() < 1e-209, "{depth}");
    for ([got], want) in normal.data.iter().zip([1.0, 0.0, 0.0]) {
        assert!((got - want).abs() < 1e-9, "{normal:?}");
    }
}
