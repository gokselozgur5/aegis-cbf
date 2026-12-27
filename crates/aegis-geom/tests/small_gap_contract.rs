//! Supported minimum gap of the GJK distance query for rotated unit boxes.
//! One sphere and box pair pins the distance excess of a small gap near the origin.

use aegis_geom::{gjk_distance, GjkOutcome, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};
use std::f64::consts::{FRAC_1_SQRT_2, PI};

const SEED: u64 = 55;
const SAMPLES: usize = 2000;
/// Pairs reported as separated at a gap of 1e-3.
const SEPARATED_AT_1E_3: usize = 2000;
/// Every sampled pair at or above this gap is separated. It equals the limit
/// named in the doc comment of `GjkOutcome::Unresolved`: "Gaps below about 1e-6".
const SUPPORTED_MINIMUM_GAP: f64 = 1e-6;
/// Gaps between the supported minimum and 1e-3. #317 failed at both.
const MIDDLE_GAPS: [f64; 2] = [1e-4, 1e-5];

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn unit_box() -> OrientedBox {
    OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

/// Unit box turned by `angle` about the unit vector `axis`.
fn turned_box(axis: [f64; 3], angle: f64) -> OrientedBox {
    let [x, y, z] = axis;
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    let mut turned = unit_box();
    turned.axes.data = [
        [c + x * x * t, x * y * t - z * s, x * z * t + y * s],
        [y * x * t + z * s, c + y * y * t, y * z * t - x * s],
        [z * x * t - y * s, z * y * t + x * s, c + z * z * t],
    ];
    turned
}

/// Deterministic values in [0.0, 1.0).
fn generator() -> impl FnMut() -> f64 {
    let mut seed = SEED;
    move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Unit boxes under pseudo-random rotations about pseudo-random axes.
fn rotated_boxes() -> impl Iterator<Item = OrientedBox> {
    let mut next = generator();
    (0..SAMPLES).map(move |_| {
        let d = [2.0 * next() - 1.0, 2.0 * next() - 1.0, 2.0 * next() - 1.0];
        let norm = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        turned_box(d.map(|v| v / norm), std::f64::consts::TAU * next())
    })
}

/// Offset of the lowest-x corner of a rotated unit box from its center.
fn lowest_corner(rotated: &OrientedBox) -> [f64; 3] {
    let axes = rotated.axes.data;
    std::array::from_fn(|row| {
        (0..3)
            .map(|col| -0.5 * axes[0][col].signum() * axes[row][col])
            .sum()
    })
}

/// Rotated unit boxes whose lowest-x corner lies `gap` beyond the face x = 0.5
/// of the unit box, at its middle, so `gap` is the exact separation.
/// A negative `gap` pushes that corner into the unit box.
fn pairs(gap: f64) -> impl Iterator<Item = OrientedBox> {
    rotated_boxes().map(move |mut right| {
        let corner = lowest_corner(&right);
        right.center = vec3(0.5 + gap - corner[0], -corner[1], -corner[2]);
        right
    })
}

/// Unit boxes turned about n = (1, 1, 0) / sqrt(2) whose lowest edge along n
/// crosses the edge x = y = 0.5 of the unit box, `gap` apart along n.
/// A negative `gap` pushes that edge into the unit box.
fn edge_pairs(gap: f64) -> impl Iterator<Item = OrientedBox> {
    let mut next = generator();
    (0..SAMPLES).map(move |_| {
        let psi = (0.1 + 0.8 * next()) * PI;
        let t = 0.6 * next() - 0.3;
        let mut right = turned_box([FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0], psi);
        let across = 1.0 + gap * FRAC_1_SQRT_2;
        right.center = vec3(across, across, t);
        right
    })
}

/// Counts of separated, touching and unresolved outcomes of the unit box against
/// each of `rights`, in that order. Every separated distance is passed to `check`.
fn tally(
    family: &str,
    gap: f64,
    rights: impl Iterator<Item = OrientedBox>,
    check: impl Fn(usize, f64),
) -> [usize; 3] {
    let mut counts = [0; 3];
    for (case, right) in rights.enumerate() {
        let outcome = gjk_distance(&unit_box(), &right, 64).unwrap();
        match outcome {
            GjkOutcome::Separated { distance, .. } => {
                check(case, distance);
                counts[0] += 1;
            }
            GjkOutcome::Touching { .. } => counts[1] += 1,
            GjkOutcome::Unresolved(_) => counts[2] += 1,
        }
    }
    let [separated, touching, unresolved] = counts;
    println!(
        "{family} pairs, seed {SEED}, {SAMPLES} samples, gap {gap:e}: separated {separated}, \
         touching {touching}, unresolved {unresolved}"
    );
    counts
}

#[test]
fn a_quarter_turn_about_z_maps_x_onto_y() {
    let axes = turned_box([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2)
        .axes
        .data;
    assert!((axes[1][0] - 1.0).abs() < 1e-15 && axes[0][0].abs() < 1e-15);
}

#[test]
fn placed_corners_lie_at_the_gap_beyond_the_face() {
    for right in pairs(1e-3) {
        let corner = lowest_corner(&right);
        let [x, y, z] = std::array::from_fn(|i| right.center.data[i][0] + corner[i]);
        assert!((x - 0.501).abs() < 1e-15 && y.abs() < 1e-15 && z.abs() < 1e-15);
    }
}

#[test]
fn gaps_below_the_supported_minimum_never_give_a_wrong_distance() {
    for gap in [1e-6, 1e-8] {
        let [_, touching, _] = tally("corner", gap, pairs(gap), |case, distance| {
            assert!(
                (distance - gap).abs() < 1e-12,
                "gap {gap:e} case {case}: {distance:e}"
            );
        });
        assert_eq!(touching, 0, "gap {gap:e}");
    }
}

#[test]
fn overlapping_boxes_are_never_separated() {
    for gap in [-1e-6, -1e-8] {
        tally("corner", gap, pairs(gap), |case, distance| {
            panic!("overlap {gap:e} case {case}: separated at {distance:e}");
        });
    }
}

#[test]
fn every_pair_at_a_gap_of_1e_3_is_separated() {
    let gap = 1e-3;
    let [separated, _, _] = tally("corner", gap, pairs(gap), |case, distance| {
        assert!((distance - gap).abs() < 1e-12, "case {case}: {distance:e}");
    });
    assert_eq!(separated, SEPARATED_AT_1E_3);
}

#[test]
fn every_corner_pair_at_the_supported_minimum_gap_is_separated() {
    let gap = SUPPORTED_MINIMUM_GAP;
    let [separated, _, _] = tally("corner", gap, pairs(gap), |case, distance| {
        assert!((distance - gap).abs() < 1e-12, "case {case}: {distance:e}");
    });
    assert_eq!(separated, SAMPLES);
}

#[test]
fn every_corner_pair_at_the_middle_gaps_is_separated() {
    for gap in MIDDLE_GAPS {
        let [separated, _, _] = tally("corner", gap, pairs(gap), |case, distance| {
            assert!(
                (distance - gap).abs() < 1e-12,
                "gap {gap:e} case {case}: {distance:e}"
            );
        });
        assert_eq!(separated, SAMPLES, "gap {gap:e}");
    }
}

#[test]
fn every_crossing_edge_pair_from_the_supported_minimum_gap_is_separated() {
    for gap in [1e-3, SUPPORTED_MINIMUM_GAP].into_iter().chain(MIDDLE_GAPS) {
        let [separated, _, _] = tally("edge", gap, edge_pairs(gap), |case, distance| {
            assert!(
                (distance - gap).abs() < 1e-12,
                "gap {gap:e} case {case}: {distance:e}"
            );
        });
        assert_eq!(separated, SAMPLES, "gap {gap:e}");
    }
}

#[test]
fn crossing_edges_below_the_supported_minimum_never_give_a_wrong_distance() {
    let gap = 1e-8;
    let [_, touching, _] = tally("edge", gap, edge_pairs(gap), |case, distance| {
        assert!((distance - gap).abs() < 1e-12, "case {case}: {distance:e}");
    });
    assert_eq!(touching, 0);
}

#[test]
fn overlapping_crossing_edges_are_never_separated() {
    for gap in [-1e-6, -1e-8] {
        tally("edge", gap, edge_pairs(gap), |case, distance| {
            panic!("overlap {gap:e} case {case}: separated at {distance:e}");
        });
    }
}

#[test]
fn a_small_gap_at_the_origin_adds_an_excess_to_the_distance() {
    let gap = 1.0 / 1_048_576.0;
    let sphere = Sphere {
        center: vec3(1.25, 1.5, 0.5),
        radius: 1.25 - gap,
    };
    let outcome = gjk_distance(&sphere, &unit_box(), 64).unwrap();
    let GjkOutcome::Separated { distance, .. } = outcome else {
        panic!("{outcome:?}");
    };
    let excess = distance - gap;
    assert!(excess > 1e-9 * gap, "{excess:e}");
    assert!(excess <= 1e-3 * distance, "{excess:e}");
    assert!(excess > 1e-10 && excess < 4e-10, "{excess:e}");
}

/// Distances of the unit box and the sphere of the test above at `gap`,
/// sphere first and box first.
fn sphere_edge_distances(gap: f64) -> [f64; 2] {
    let sphere = Sphere {
        center: vec3(1.25, 1.5, 0.5),
        radius: 1.25 - gap,
    };
    [
        gjk_distance(&sphere, &unit_box(), 64),
        gjk_distance(&unit_box(), &sphere, 64),
    ]
    .map(|outcome| match outcome.unwrap() {
        GjkOutcome::Separated { distance, .. } => distance,
        other => panic!("gap {gap:e}: {other:?}"),
    })
}

/// Guards the doc of `gjk_distance`: "by at most 1e-3 of the distance".
/// Update both together.
#[test]
fn the_excess_stays_within_the_cap_where_the_cap_decides() {
    let gap = 1.0 / 4_194_304.0;
    for distance in sphere_edge_distances(gap) {
        let excess = distance - gap;
        assert!(excess <= 1e-3 * distance, "{excess:e}");
    }
}

/// Guards the doc of `gjk_distance`: "by about 1.8e-15 times the squared size
/// of the shapes, divided by the distance". Update both together.
#[test]
fn the_excess_stays_within_the_rounding_share_where_rounding_decides() {
    let gap = 1.0 / 262_144.0;
    for distance in sphere_edge_distances(gap) {
        let excess = distance - gap;
        assert!(excess * distance <= 2e-15, "{excess:e}");
    }
}
