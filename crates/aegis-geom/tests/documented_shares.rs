//! Measurements behind the counts stated in the doc comments of `GjkOutcome`.

use aegis_geom::{gjk_distance, GjkOutcome, GjkStop, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

fn vec3(v: [f64; 3]) -> ColVec<3> {
    Mat {
        data: v.map(|x| [x]),
    }
}

/// Counts, sphere first and box first, the pairs of 4000 that `unresolved`
/// reports. `draw` takes the values of one pair and returns the half extents of
/// a box at the origin, and the radius and center of a sphere.
fn tally(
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
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let boxed = OrientedBox {
            center: vec3([0.0; 3]),
            axes: Mat { data: axes },
            half_extents,
        };
        let ball = Sphere {
            center: vec3(center),
            radius,
        };
        for (count, box_first) in counts.iter_mut().zip([false, true]) {
            *count += usize::from(unresolved(&boxed, &ball, box_first));
        }
    }
    counts
}

/// A sphere of radius 0.4 at a gap of 0.001 from a corner of a box.
fn corner_counts() -> [usize; 2] {
    let draw = |next: &mut dyn FnMut() -> f64| {
        let u = [next(), next(), next()];
        let norm = u.iter().map(|v| v * v).sum::<f64>().sqrt();
        let half = [0.5, 1.0, 0.75];
        let center = std::array::from_fn(|i| half[i] + (0.4 + 1e-3) * (u[i] / norm));
        (half, 0.4, center)
    };
    tally(draw, |boxed, ball, box_first| {
        let query = |max_iter| {
            if box_first {
                gjk_distance(boxed, ball, max_iter).unwrap()
            } else {
                gjk_distance(ball, boxed, max_iter).unwrap()
            }
        };
        let limited = query(64) == GjkOutcome::Unresolved(GjkStop::IterationLimit);
        if limited {
            let long = query(128);
            assert!(
                matches!(long, GjkOutcome::Separated { distance, .. }
                    if (distance - 1e-3).abs() < 1e-9),
                "{ball:?} gave {long:?}"
            );
        }
        limited
    })
}

// Guards the `GjkOutcome::Unresolved` doc sentence, update both together:
// "Nearest to a corner of that box at a gap of 0.001, about 7 percent of such
// queries need more than 64 iterations, and the sampled pairs resolve with 128."
#[test]
fn about_7_percent_of_corner_queries_exceed_64_iterations() {
    let counts = corner_counts();
    println!("corner, axis aligned: {counts:?} of 4000");
    assert!(counts.iter().all(|c| (200..=360).contains(c)), "{counts:?}");
}
