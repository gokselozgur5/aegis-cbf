use aegis_geom::{epa_penetration, EpaOutcome, OrientedBox};
use aegis_linalg::{ColVec, Mat};

const STEP: f64 = 1e-6;
const UPRIGHT: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn cube([x, y, z]: [f64; 3], axes: [[f64; 3]; 3]) -> OrientedBox {
    OrientedBox {
        center: Mat {
            data: [[x], [y], [z]],
        },
        axes: Mat { data: axes },
        half_extents: [0.5; 3],
    }
}

fn contact(left: &OrientedBox, right: &OrientedBox) -> (f64, ColVec<3>) {
    let outcome = epa_penetration::<64, 124, _, _>(left, right, 64);
    let Ok(EpaOutcome::Penetrating { depth, normal }) = outcome else {
        panic!("{left:?} {right:?}: {outcome:?}");
    };
    (depth, normal)
}

fn shifted_depth(left: &OrientedBox, right: &OrientedBox, axis: usize, step: f64) -> f64 {
    let mut moved = *right;
    if let Some([value]) = moved.center.data.get_mut(axis) {
        *value += step;
    }
    contact(left, &moved).0
}

/// Central difference of the depth with respect to the centre of `right`.
fn gradient(left: &OrientedBox, right: &OrientedBox) -> [f64; 3] {
    core::array::from_fn(|axis| {
        let shifted = |step| shifted_depth(left, right, axis, step);
        (shifted(STEP) - shifted(-STEP)) / (2.0 * STEP)
    })
}

/// The depth has no gradient where its one-sided differences disagree.
fn is_tie(left: &OrientedBox, right: &OrientedBox) -> bool {
    let (depth, _) = contact(left, right);
    (0..3).any(|axis| {
        let changed = |step| (shifted_depth(left, right, axis, step) - depth) / step;
        (changed(STEP) - changed(-STEP)).abs() > 1e-3
    })
}

/// Moving `right` along the normal lowers the depth, so `n = -gradient`.
fn agrees(normal: [f64; 3], gradient: [f64; 3]) -> bool {
    let mut pairs = normal.iter().zip(gradient);
    pairs.all(|(n, g)| (n + g).abs() < 1e-5)
}

fn check(right: OrientedBox, expected_depth: f64, expected: [f64; 3]) {
    let left = cube([0.0; 3], UPRIGHT);
    let (depth, normal) = contact(&left, &right);
    assert!((depth - expected_depth).abs() < 1e-9, "{right:?}: {depth}");
    let normal = normal.data.map(|[value]| value);
    for (got, want) in normal.iter().zip(expected) {
        assert!((got - want).abs() < 1e-9, "{right:?}: {normal:?}");
    }
    assert!(!is_tie(&left, &right), "{right:?}: classified as a tie");
    let slope = gradient(&left, &right);
    assert!(agrees(normal, slope), "{right:?}: {normal:?} {slope:?}");
    let flipped = normal.map(|value| -value);
    assert!(!agrees(flipped, slope), "{right:?}: {flipped:?} {slope:?}");
}

#[test]
fn axis_aligned_normal_matches_finite_differences() {
    let right = cube([0.75, 0.25, 0.125], UPRIGHT);
    check(right, 0.25, [1.0, 0.0, 0.0]);
}

#[test]
fn rotated_normal_matches_finite_differences() {
    let axes = [[0.8, -0.6, 0.0], [0.6, 0.8, 0.0], [0.0, 0.0, 1.0]];
    let right = cube([0.8, 0.6, 0.125], axes);
    check(right, 0.2, [0.8, 0.6, 0.0]);
}

#[test]
fn equal_overlaps_are_classified_as_a_tie() {
    let left = cube([0.0; 3], UPRIGHT);
    let right = cube([0.75, 0.75, 0.125], UPRIGHT);
    assert!(is_tie(&left, &right), "{right:?}: classified as smooth");
}
