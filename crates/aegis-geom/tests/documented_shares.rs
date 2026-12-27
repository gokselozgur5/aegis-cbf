//! Measurements behind the counts stated in the doc comments of `GjkOutcome`.

use aegis_geom::{
    gjk_distance, gjk_distance_with_touching, sphere_distance, GjkOutcome, GjkStop, OrientedBox,
    Sphere,
};
use aegis_linalg::{ColVec, Mat};

fn vec3(v: [f64; 3]) -> ColVec<3> {
    Mat {
        data: v.map(|x| [x]),
    }
}

/// Rotation about a pseudo-random axis by a pseudo-random angle.
fn rotation(next: &mut dyn FnMut() -> f64) -> [[f64; 3]; 3] {
    let d = [2.0 * next() - 1.0, 2.0 * next() - 1.0, 2.0 * next() - 1.0];
    let norm = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    let [x, y, z] = d.map(|v| v / norm);
    let (s, c) = (std::f64::consts::TAU * next()).sin_cos();
    let t = 1.0 - c;
    [
        [c + x * x * t, x * y * t - z * s, x * z * t + y * s],
        [y * x * t + z * s, c + y * y * t, y * z * t - x * s],
        [z * x * t - y * s, z * y * t + x * s, c + z * z * t],
    ]
}

/// Counts, sphere first and box first, the pairs of 4000 that `unresolved`
/// reports. `draw` takes the values of one pair and returns the half extents of
/// a box at the origin, and the radius and center of a sphere. With `rotated`,
/// both are then turned about the origin.
fn tally(
    rotated: bool,
    mut draw: impl FnMut(&mut dyn FnMut() -> f64) -> ([f64; 3], f64, [f64; 3]),
    unresolved: impl Fn(&OrientedBox, &Sphere, bool) -> bool,
) -> [usize; 2] {
    let mut seed = 55_u64;
    // Deterministic values in [0.0, 1.0).
    let mut next = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut counts = [0; 2];
    for _ in 0..4000 {
        let (half_extents, radius, center) = draw(&mut next);
        let axes = if rotated {
            rotation(&mut next)
        } else {
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        };
        let turned = axes.map(|row| row.iter().zip(center).map(|(a, c)| a * c).sum());
        let boxed = OrientedBox {
            center: vec3([0.0; 3]),
            axes: Mat { data: axes },
            half_extents,
        };
        let ball = Sphere {
            center: vec3(turned),
            radius,
        };
        for (count, box_first) in counts.iter_mut().zip([false, true]) {
            *count += usize::from(unresolved(&boxed, &ball, box_first));
        }
    }
    counts
}

/// A sphere of radius 0.4 at a gap of 0.001 from a corner of a box. Every pair
/// has to resolve to that gap, with 64 iterations or with 128.
fn corner_counts(rotated: bool) -> [usize; 2] {
    let draw = |next: &mut dyn FnMut() -> f64| {
        let u = [next(), next(), next()];
        let norm = u.iter().map(|v| v * v).sum::<f64>().sqrt();
        let half = [0.5, 1.0, 0.75];
        let center = std::array::from_fn(|i| half[i] + (0.4 + 1e-3) * (u[i] / norm));
        (half, 0.4, center)
    };
    tally(rotated, draw, |boxed, ball, box_first| {
        let query = |max_iter| {
            if box_first {
                gjk_distance(boxed, ball, max_iter).unwrap()
            } else {
                gjk_distance(ball, boxed, max_iter).unwrap()
            }
        };
        let short = query(64);
        let limited = short == GjkOutcome::Unresolved(GjkStop::IterationLimit);
        let outcome = if limited { query(128) } else { short };
        assert!(
            matches!(outcome, GjkOutcome::Separated { distance, .. }
                if (distance - 1e-3).abs() < 1e-9),
            "{ball:?} gave {outcome:?}"
        );
        limited
    })
}

// Guards the `GjkOutcome::Unresolved` doc sentence, update both together:
// "Nearest to a corner of that box at a gap of 0.001, about 7 percent of such
// queries need more than 64 iterations, and the sampled pairs resolve with 128."
#[test]
fn about_7_percent_of_corner_queries_exceed_64_iterations() {
    let counts = corner_counts(false);
    println!("corner, axis aligned: {counts:?} of 4000");
    assert!(counts.iter().all(|c| (200..=360).contains(c)), "{counts:?}");
}

// Guards the same sentence for a rotated box, update both together:
// "about 7 percent of such queries need more than 64 iterations, and the sampled
// pairs resolve with 128."
#[test]
fn about_7_percent_of_rotated_corner_queries_exceed_64_iterations() {
    let counts = corner_counts(true);
    println!("corner, rotated: {counts:?} of 4000");
    assert!(counts.iter().all(|c| (200..=360).contains(c)), "{counts:?}");
}

/// A unit sphere in exact contact with an edge of a unit box, at a touching
/// threshold of 3e-9.
fn edge_contact_counts(rotated: bool) -> [usize; 2] {
    let draw = |next: &mut dyn FnMut() -> f64| {
        let phi = next() * std::f64::consts::FRAC_PI_2;
        let t = next() - 0.5;
        ([0.5; 3], 1.0, [0.5 + phi.cos(), 0.5 + phi.sin(), t])
    };
    tally(rotated, draw, |boxed, ball, box_first| {
        let outcome = if box_first {
            gjk_distance_with_touching(boxed, ball, 64, 3e-9).unwrap()
        } else {
            gjk_distance_with_touching(ball, boxed, 64, 3e-9).unwrap()
        };
        assert!(
            !matches!(outcome, GjkOutcome::Separated { .. }),
            "{ball:?} gave {outcome:?}"
        );
        matches!(outcome, GjkOutcome::Unresolved(_))
    })
}

// Guards the `GjkOutcome::Touching` doc sentence, update both together:
// "Contact of a unit sphere with an edge of an axis aligned unit box does so for
// about 2 percent of the positions at a threshold of 3e-9".
#[test]
fn about_2_percent_of_edge_contacts_are_unresolved() {
    let counts = edge_contact_counts(false);
    println!("edge contact, axis aligned: {counts:?} of 4000");
    assert!(counts.iter().all(|c| (40..=120).contains(c)), "{counts:?}");
}

// Guards the end of the same sentence, update both together:
// "and about 0.8 percent with the box rotated."
#[test]
fn about_0_8_percent_of_rotated_edge_contacts_are_unresolved() {
    let counts = edge_contact_counts(true);
    println!("edge contact, rotated: {counts:?} of 4000");
    assert!(counts.iter().all(|c| (12..=56).contains(c)), "{counts:?}");
}

/// A sphere of radius 0.4 at `gap` from an edge of a box, nearest to it. Counts
/// the queries that do not return `Separated` at that gap.
fn edge_gap_counts(rotated: bool, gap: f64) -> [usize; 2] {
    let draw = move |next: &mut dyn FnMut() -> f64| {
        let phi = next() * std::f64::consts::FRAC_PI_2;
        let t = 1.5 * (next() - 0.5);
        let reach = 0.4 + gap;
        let center = [0.5 + reach * phi.cos(), 1.0 + reach * phi.sin(), t];
        ([0.5, 1.0, 0.75], 0.4, center)
    };
    tally(rotated, draw, move |boxed, ball, box_first| {
        let outcome = if box_first {
            gjk_distance(boxed, ball, 64).unwrap()
        } else {
            gjk_distance(ball, boxed, 64).unwrap()
        };
        !matches!(outcome, GjkOutcome::Separated { distance, .. }
            if (distance - gap).abs() < 1e-9)
    })
}

// Guards the `GjkOutcome::Unresolved` doc sentence, update both together:
// "A sphere of radius 0.4 nearest to an edge of a box with half extents 0.5, 1.0
// and 0.75 ended here at 64 iterations in none of 4000 sampled queries, with the
// box axis aligned or rotated, at each gap of 0.1, 0.01 and 0.001."
#[test]
fn no_edge_query_is_unresolved() {
    for gap in [0.1, 0.01, 0.001] {
        let counts = edge_gap_counts(false, gap);
        println!("edge gap {gap}, axis aligned: {counts:?} of 4000");
        assert_eq!(counts, [0, 0], "gap {gap}");
    }
}

// Guards the same sentence for a rotated box, update both together:
// "A sphere of radius 0.4 nearest to an edge of a box with half extents 0.5, 1.0
// and 0.75 ended here at 64 iterations in none of 4000 sampled queries, with the
// box axis aligned or rotated, at each gap of 0.1, 0.01 and 0.001."
#[test]
fn no_rotated_edge_query_is_unresolved() {
    for gap in [0.1, 0.01, 0.001] {
        let counts = edge_gap_counts(true, gap);
        println!("edge gap {gap}, rotated: {counts:?} of 4000");
        assert_eq!(counts, [0, 0], "gap {gap}");
    }
}

/// A sphere of radius half the center distance `d`, next to an edge of a
/// rotated unit box.
fn close_center_counts(d: f64) -> [usize; 2] {
    let draw = move |next: &mut dyn FnMut() -> f64| {
        let phi = next() * std::f64::consts::FRAC_PI_2;
        let t = next() - 0.5;
        let center = [0.5 + d * phi.cos(), 0.5 + d * phi.sin(), t];
        ([0.5; 3], d / 2.0, center)
    };
    tally(true, draw, |boxed, ball, _| {
        let outcome = sphere_distance(ball, boxed, 64, 1e-9).unwrap();
        matches!(outcome, GjkOutcome::Unresolved(_))
    })
}

// Guards the `sphere_distance` doc sentence, update both together:
// "Next to an edge of a rotated unit box it was about 2 percent of the positions
// at center distances from 1e-6 to 1e-4, and none of 4000 at 1e-2."
#[test]
fn about_2_percent_of_close_center_edge_queries_are_unresolved() {
    for d in [1e-6, 1e-5, 1e-4] {
        let counts = close_center_counts(d);
        println!("close center {d}, rotated edge: {counts:?} of 4000");
        assert!(
            counts.iter().all(|c| (20..=200).contains(c)),
            "{d}: {counts:?}"
        );
    }
    assert_eq!(close_center_counts(1e-2), [0, 0]);
}
