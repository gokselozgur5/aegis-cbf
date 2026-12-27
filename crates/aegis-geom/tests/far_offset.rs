//! Unit shapes at a small gap, translated far from the origin (#301).

use aegis_geom::{gjk_distance, GjkOutcome, OrientedBox, Sphere, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};

const OFFSET: f64 = 1e5;
const GAP: f64 = 0.001;

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn unit_box(offset: f64) -> OrientedBox {
    OrientedBox {
        center: vec3(offset, offset, offset),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

fn shift(center: ColVec<3>, offset: f64) -> ColVec<3> {
    Mat {
        data: center.data.map(|[value]| [value + offset]),
    }
}

fn query<R: SupportWitnessMap>(other: &R, offset: f64) -> GjkOutcome {
    gjk_distance(&unit_box(offset), other, 64).unwrap()
}

/// Deterministic values in [-1.0, 1.0).
fn random(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    2.0 * ((*seed >> 11) as f64 / (1u64 << 53) as f64) - 1.0
}

/// A unit sphere whose surface is `gap` from the box surface at the origin.
/// A negative gap makes them overlap by that much.
fn ball(seed: &mut u64, gap: f64) -> Sphere {
    let (near, away) = loop {
        let q = [(); 3].map(|()| 1.5 * random(seed));
        let near = q.map(|v| v.clamp(-0.5, 0.5));
        let away = [q[0] - near[0], q[1] - near[1], q[2] - near[2]];
        if away.iter().any(|v| *v != 0.0) {
            break (near, away);
        }
    };
    let norm = away.iter().map(|v| v * v).sum::<f64>().sqrt();
    let [x, y, z] = [0, 1, 2].map(|i| near[i] + (1.0 + gap) * away[i] / norm);
    Sphere {
        center: vec3(x, y, z),
        radius: 1.0,
    }
}

/// Queries the pair with both shapes translated by `offset`.
fn ball_at(mut ball: Sphere, offset: f64) -> GjkOutcome {
    ball.center = shift(ball.center, offset);
    query(&ball, offset)
}

#[test]
fn sphere_sweep_keeps_every_separation_far_from_the_origin() {
    let mut seed = 5862_u64;
    let mut compared = 0;
    for case in 0..3000 {
        let pair = ball(&mut seed, GAP);
        // Some pairs exceed the iteration bound even at the origin.
        let GjkOutcome::Separated { distance, .. } = ball_at(pair, 0.0) else {
            continue;
        };
        compared += 1;
        let far = ball_at(pair, OFFSET);
        let GjkOutcome::Separated {
            distance: moved, ..
        } = far
        else {
            panic!("case {case}: {pair:?} gave {far:?}");
        };
        assert!((moved - distance).abs() < 1e-9, "case {case}: {moved}");
    }
    assert!(compared > 2500, "compared {compared}");
}

#[test]
fn overlapping_spheres_are_never_separated_far_from_the_origin() {
    let mut seed = 5862_u64;
    for case in 0..3000 {
        let pair = ball(&mut seed, -GAP);
        let far = ball_at(pair, OFFSET);
        assert!(
            !matches!(far, GjkOutcome::Separated { .. }),
            "case {case}: {pair:?} gave {far:?}"
        );
    }
}

/// First failing pair of the sphere sweep below: case 2244.
#[test]
fn sphere_near_a_box_corner_resolves_far_from_the_origin() {
    let mut ball = Sphere {
        center: vec3(
            0.578_033_796_842_789_9,
            1.309_278_325_656_663_9,
            -1.083_935_200_318_516_8,
        ),
        radius: 1.0,
    };
    let near = query(&ball, 0.0);
    let GjkOutcome::Separated { distance, .. } = near else {
        panic!("expected separation at the origin, got {near:?}");
    };
    ball.center = shift(ball.center, OFFSET);
    let far = query(&ball, OFFSET);
    let GjkOutcome::Separated {
        distance: moved, ..
    } = far
    else {
        panic!("expected separation at the offset, got {far:?}");
    };
    assert!((moved - distance).abs() < 1e-9, "{moved} != {distance}");
}

/// A rotated unit box whose lowest corner is `gap` beyond the face at x = 0.5.
fn rotated(seed: &mut u64, gap: f64) -> OrientedBox {
    let [w, x, y, z] = [(); 4].map(|()| random(seed));
    let s = 2.0 / (w * w + x * x + y * y + z * z);
    let axes = [
        [
            1.0 - s * (y * y + z * z),
            s * (x * y - z * w),
            s * (x * z + y * w),
        ],
        [
            s * (x * y + z * w),
            1.0 - s * (x * x + z * z),
            s * (y * z - x * w),
        ],
        [
            s * (x * z - y * w),
            s * (y * z + x * w),
            1.0 - s * (x * x + y * y),
        ],
    ];
    // Offset from the center to the corner with the lowest x.
    let corner = axes.map(|row| {
        (0..3)
            .map(|col| -0.5 * axes[0][col].signum() * row[col])
            .sum::<f64>()
    });
    let mut other = unit_box(0.0);
    other.axes.data = axes;
    other.center = vec3(
        0.5 + gap - corner[0],
        0.3 * random(seed) - corner[1],
        0.3 * random(seed) - corner[2],
    );
    other
}

fn box_at(mut other: OrientedBox, offset: f64) -> GjkOutcome {
    other.center = shift(other.center, offset);
    query(&other, offset)
}

#[test]
fn rotated_box_sweep_matches_the_origin_and_keeps_overlaps() {
    let mut seed = 5862_u64;
    for case in 0..3000 {
        let mut again = seed;
        let apart = rotated(&mut seed, GAP);
        let near = box_at(apart, 0.0);
        let far = box_at(apart, OFFSET);
        let (
            GjkOutcome::Separated { distance, .. },
            GjkOutcome::Separated {
                distance: moved, ..
            },
        ) = (near, far)
        else {
            panic!("case {case}: {apart:?} gave {near:?} and {far:?}");
        };
        assert!((moved - distance).abs() < 1e-9, "case {case}: {moved}");
        let deep = box_at(rotated(&mut again, -GAP), OFFSET);
        assert!(
            !matches!(deep, GjkOutcome::Separated { .. }),
            "case {case}: overlap gave {deep:?}"
        );
    }
}

#[test]
fn sphere_distance_error_grows_with_the_offset() {
    for offset in [1e3, 1e5, 1e6, 1e7] {
        let mut seed = 5862_u64;
        let mut compared = 0;
        for case in 0..1000 {
            let pair = ball(&mut seed, GAP);
            // Some pairs exceed the iteration bound.
            let GjkOutcome::Separated { distance, .. } = ball_at(pair, offset) else {
                continue;
            };
            compared += 1;
            // The reference uses the center as rounded by the shift.
            let center = shift(shift(pair.center, offset), -offset);
            let away = center.data.map(|[v]| v - v.clamp(-0.5, 0.5));
            let exact = away.iter().map(|v| v * v).sum::<f64>().sqrt() - pair.radius;
            let error = (distance - exact).abs();
            assert!(
                error < 1e-14 * offset,
                "offset {offset}, case {case}: {error}"
            );
        }
        assert!(compared > 900, "offset {offset}: compared {compared}");
    }
}

/// The sphere center is (0.5, 0.75, 1.5) from the box corner, which has length
/// 1.75, so the gap is exact at this offset.
#[test]
fn far_offset_error_exceeds_the_stalled_bound() {
    let (offset, gap) = (1_048_576.0, 1.0 / 1024.0);
    let ball = Sphere {
        center: vec3(1.0, 1.25, 2.0),
        radius: 1.75 - gap,
    };
    let GjkOutcome::Separated { distance, .. } = ball_at(ball, offset) else {
        panic!("expected separation");
    };
    let excess = distance - gap;
    assert!(excess > 1e-9 * distance, "excess {excess:e}");
    assert!(excess <= 4.4e-15 * offset, "excess {excess:e}");
}
