use aegis_geom::{gjk_distance, GjkOutcome, GjkStop, OrientedBox, Sphere};
use aegis_linalg::{ColVec, Mat};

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

fn sphere(x: f64) -> Sphere {
    Sphere {
        center: vec3(x, 0.0, 0.0),
        radius: 1.0,
    }
}

fn assert_near(actual: ColVec<3>, expected: ColVec<3>, tolerance: f64) {
    for ([a], [e]) in actual.data.iter().zip(expected.data.iter()) {
        assert!((a - e).abs() < tolerance, "{actual:?} != {expected:?}");
    }
}

#[test]
fn separated_box_and_sphere_report_distance_and_witnesses() {
    let outcome = gjk_distance(&unit_box(), &sphere(2.5), 64).unwrap();
    let GjkOutcome::Separated {
        distance,
        left,
        right,
    } = outcome
    else {
        panic!("expected separation, got {outcome:?}");
    };
    assert!((distance - 1.0).abs() < 1e-9, "distance {distance}");
    assert_near(left, vec3(0.5, 0.0, 0.0), 1e-9);
    assert_near(right, vec3(1.5, 0.0, 0.0), 1e-9);
}

#[test]
fn grazing_sphere_is_touching() {
    let outcome = gjk_distance(&unit_box(), &sphere(1.5), 64).unwrap();
    let GjkOutcome::Touching { left, right } = outcome else {
        panic!("expected touching, got {outcome:?}");
    };
    assert_near(left, vec3(0.5, 0.0, 0.0), 1e-5);
    assert_near(right, left, 1e-9);
}

#[test]
fn exhausted_iteration_bound_is_unresolved() {
    for max_iter in [0, 1] {
        let outcome = gjk_distance(&unit_box(), &sphere(2.5), max_iter).unwrap();
        assert_eq!(outcome, GjkOutcome::Unresolved(GjkStop::IterationLimit));
    }
}

#[test]
fn face_to_face_boxes_report_a_small_gap() {
    let mut seed = 55_u64;
    // Deterministic values in [0.1, 1.0).
    let mut extent = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        0.1 + 0.9 * (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    for case in 0..3000 {
        let mut left = unit_box();
        let mut right = unit_box();
        left.half_extents = [extent(), extent(), extent()];
        right.half_extents = [extent(), extent(), extent()];
        let axis = case % 3;
        let side = if case % 2 == 0 { 1.0 } else { -1.0 };
        let reach = left.half_extents[axis] + right.half_extents[axis];
        right.center.data[axis][0] = side * (reach + 0.001);
        // Every other block of six also slides the right box along the faces.
        if case % 12 >= 6 {
            let other = (axis + 1) % 3;
            right.center.data[other][0] = 0.4 * (extent() - 0.55);
        }
        let outcome = gjk_distance(&left, &right, 64).unwrap();
        let GjkOutcome::Separated {
            distance,
            left: on_left,
            right: on_right,
        } = outcome
        else {
            panic!("case {case}: {left:?} {right:?} gave {outcome:?}");
        };
        assert!((distance - 0.001).abs() < 1e-9, "case {case}: {distance}");
        let span = on_right.data[axis][0] - on_left.data[axis][0];
        assert!((span - side * 0.001).abs() < 1e-9, "case {case}: {span}");
    }
}

#[test]
fn near_grazing_sphere_never_reports_a_wrong_distance() {
    for step in 0..400 {
        let gap = 1e-8;
        let mut ball = sphere(1.5 + gap);
        ball.center.data[1][0] = f64::from(step % 20) / 25.0 - 0.4;
        ball.center.data[2][0] = f64::from(step / 20) / 25.0 - 0.4;
        match gjk_distance(&unit_box(), &ball, 64).unwrap() {
            GjkOutcome::Separated { distance, .. } => {
                assert!((distance - gap).abs() < 1e-10, "step {step}: {distance}");
            }
            GjkOutcome::Unresolved(_) => {}
            touching => panic!("step {step}: {touching:?}"),
        }
    }
}

#[test]
fn sphere_pairs_at_small_gaps_resolve_within_128_iterations() {
    let mut seed = 55_u64;
    // Deterministic values in [-1.0, 1.0).
    let mut component = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        2.0 * ((seed >> 11) as f64 / (1u64 << 53) as f64) - 1.0
    };
    // Guards the `GjkOutcome::Unresolved` doc sentence, update both together:
    // "of 2000 unit sphere pairs per gap, about 15 at a gap of 1e-3 and about
    // 140 at 1e-5 need more than 64 iterations, and all resolve with 128".
    for (gap, documented) in [(1e-3, 10..=20), (1e-5, 110..=170)] {
        let mut limited = 0;
        for case in 0..2000 {
            let d = [component(), component(), component()];
            let norm = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            let [x, y, z] = d.map(|v| (2.0 + gap) * (v / norm));
            let mut ball = sphere(x);
            ball.center = vec3(x, y, z);
            let short = gjk_distance(&sphere(0.0), &ball, 64).unwrap();
            limited += usize::from(short == GjkOutcome::Unresolved(GjkStop::IterationLimit));
            let outcome = gjk_distance(&sphere(0.0), &ball, 128).unwrap();
            let GjkOutcome::Separated { distance, .. } = outcome else {
                panic!("gap {gap} case {case}: {ball:?} gave {outcome:?}");
            };
            let expected = (x * x + y * y + z * z).sqrt() - 2.0;
            assert!(
                (distance - expected).abs() < 1e-9,
                "case {case}: {distance}"
            );
        }
        println!("gap {gap}: {limited} of 2000 limited at 64");
        assert!(documented.contains(&limited), "gap {gap}: {limited}");
    }
}

#[test]
fn sphere_pair_at_gap_1e_3_resolves_within_64_iterations() {
    let mut ball = sphere(0.0);
    ball.center = vec3(
        -1.939_495_182_237_168,
        -0.418_701_604_178_909_84,
        0.258_937_067_135_668_55,
    );
    for max_iter in [64, 128] {
        let outcome = gjk_distance(&sphere(0.0), &ball, max_iter).unwrap();
        let GjkOutcome::Separated { distance, .. } = outcome else {
            panic!("expected separation, got {outcome:?}");
        };
        assert!((distance - 1e-3).abs() < 1e-9, "distance {distance}");
    }
}

#[test]
fn rotated_box_at_a_tiny_gap_ends_on_a_repeated_support_point() {
    let mut right = unit_box();
    // Rotations by the 3-4-5 angle about z and then x.
    right.axes.data = [[0.6, -0.48, 0.64], [0.8, 0.36, -0.48], [0.0, 0.8, 0.6]];
    // The nearest corner of the right box is 1e-8 beyond the left face.
    right.center = vec3(0.5 + 0.5 * (0.6 + 0.48 + 0.64) + 1e-8, 0.0, 0.0);
    assert_eq!(
        gjk_distance(&unit_box(), &right, 64),
        Ok(GjkOutcome::Unresolved(GjkStop::DuplicateSupport))
    );
}

#[test]
fn rotated_box_at_a_gap_of_1e_4_resolves() {
    let mut right = unit_box();
    right.axes.data = [
        [
            -0.999_917_772_260_338_4,
            0.000_116_530_412_277_467_02,
            0.012_823_226_527_867_25,
        ],
        [
            -0.012_823_755_999_003_721,
            -0.009_086_326_210_052_353,
            -0.999_876_487_351_354,
        ],
        [0.0, -0.999_958_711_695_971_7, 0.009_087_073_419_559_782],
    ];
    right.center = vec3(1.006_528_764_600_241_4, 0.0, 0.0);
    for max_iter in [64, 256] {
        let outcome = gjk_distance(&unit_box(), &right, max_iter).unwrap();
        let GjkOutcome::Separated { distance, .. } = outcome else {
            panic!("expected separation, got {outcome:?}");
        };
        assert!((distance - 1e-4).abs() < 1e-9, "distance {distance}");
    }
}

#[test]
fn nearly_face_aligned_box_resolves_at_a_gap_of_0_1() {
    let mut right = unit_box();
    right.axes.data = [
        [
            0.999_998_908_238_722_3,
            -0.001_477_662_233_695_140_7,
            5.973_826_079_979_919e-6,
        ],
        [
            -0.001_477_654_389_621_263_8,
            -0.999_956_265_178_571_5,
            0.009_234_948_165_910_561,
        ],
        [
            -7.672_569_319_135_177e-6,
            -0.009_234_946_910_802_082,
            -0.999_957_356_939_127_9,
        ],
    ];
    right.center = vec3(1.100_741_272_149_248_7, 0.0, 0.0);
    for max_iter in [64, 256] {
        let outcome = gjk_distance(&unit_box(), &right, max_iter).unwrap();
        let GjkOutcome::Separated { distance, .. } = outcome else {
            panic!("expected separation, got {outcome:?}");
        };
        assert!(
            (distance - 0.100_002_473_918_61).abs() < 1e-9,
            "distance {distance}"
        );
    }
}

#[test]
fn nearly_aligned_box_can_reach_the_iteration_bound_at_a_gap_of_10() {
    let mut right = unit_box();
    right.axes.data = [
        [
            0.999_999_999_999_993_1,
            -1.163_787_690_462_578_4e-7,
            -1.070_185_677_150_144_5e-8,
        ],
        [
            1.163_787_704_042_412_6e-7,
            0.999_999_999_999_985_2,
            1.265_628_078_323_884e-7,
        ],
        [
            1.070_184_200_391_920_8e-8,
            -1.265_628_090_810_999_3e-7,
            0.999_999_999_999_991_9,
        ],
    ];
    right.center = vec3(11.000_000_063_540_309, 0.0, 0.0);
    for max_iter in [64, 256] {
        assert_eq!(
            gjk_distance(&unit_box(), &right, max_iter),
            Ok(GjkOutcome::Unresolved(GjkStop::IterationLimit))
        );
    }
}

/// Distance from the right box corner with the lowest x to the unit box.
fn corner_distance(right: &OrientedBox) -> f64 {
    let axes = right.axes.data;
    let sq: f64 = (0..3)
        .map(|row| {
            let reach: f64 = (0..3)
                .map(|col| -axes[0][col].signum() * axes[row][col])
                .sum();
            let corner = right.center.data[row][0] + 0.5 * reach;
            (corner.abs() - 0.5).max(0.0).powi(2)
        })
        .sum();
    sq.sqrt()
}

#[test]
fn tilted_box_resolves_at_a_gap_of_1e_3() {
    let mut right = unit_box();
    right.axes.data = [
        [
            0.999_968_361_785_589_7,
            -0.002_703_281_511_610_49,
            -0.007_481_155_560_576_051_5,
        ],
        [
            0.002_741_193_642_627_406_4,
            0.999_983_430_472_105_3,
            0.005_062_078_491_482_941,
        ],
        [
            0.007_467_347_378_163_96,
            -0.005_082_425_632_441_662,
            0.999_959_203_004_214_8,
        ],
    ];
    right.center = vec3(1.006_076_399_430_985_8, 0.0, 0.0);
    let outcome = gjk_distance(&unit_box(), &right, 64).unwrap();
    let GjkOutcome::Separated { distance, .. } = outcome else {
        panic!("expected separation, got {outcome:?}");
    };
    let upper = corner_distance(&right);
    assert!(
        distance > 1e-3 - 1e-9 && distance < upper + 1e-9,
        "distance {distance} above {upper}"
    );
}

#[test]
fn tilted_boxes_at_a_gap_of_1e_2_all_resolve() {
    let mut seed = 55_u64;
    // Deterministic values in [0.0, 1.0).
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    for case in 0..2000 {
        let d = [2.0 * next() - 1.0, 2.0 * next() - 1.0, 2.0 * next() - 1.0];
        let norm = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        let [x, y, z] = d.map(|v| v / norm);
        let (s, c) = (0.01 * next()).sin_cos();
        let t = 1.0 - c;
        let mut right = unit_box();
        right.axes.data = [
            [c + x * x * t, x * y * t - z * s, x * z * t + y * s],
            [y * x * t + z * s, c + y * y * t, y * z * t - x * s],
            [z * x * t - y * s, z * y * t + x * s, c + z * z * t],
        ];
        let reach: f64 = right.axes.data[0].iter().map(|v| v.abs()).sum();
        right.center = vec3(0.5 + 0.5 * reach + 1e-2, 0.0, 0.0);
        let outcome = gjk_distance(&unit_box(), &right, 64).unwrap();
        let GjkOutcome::Separated { distance, .. } = outcome else {
            panic!("case {case}: {right:?} gave {outcome:?}");
        };
        let upper = corner_distance(&right);
        assert!(
            distance > 1e-2 - 1e-9 && distance < upper + 1e-9,
            "case {case}: {distance} above {upper}"
        );
    }
}
