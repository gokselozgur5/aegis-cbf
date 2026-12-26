use aegis_geom::{gjk_distance_bound, DistanceBound, Sphere};
use aegis_linalg::Mat;

fn sphere(x: f64, y: f64, z: f64) -> Sphere {
    Sphere {
        center: Mat {
            data: [[x], [y], [z]],
        },
        radius: 0.5,
    }
}

#[test]
fn interrupted_query_contains_the_exact_distance() {
    let exact = 9.2_f64.sqrt() - 1.0;
    let (left, right) = (sphere(0.0, 0.0, 0.0), sphere(3.0, 0.4, 0.2));
    for budget in [1, 2, 4, 8] {
        let bound = gjk_distance_bound(&left, &right, budget).unwrap();
        assert!(matches!(bound, DistanceBound::Separated { .. }));
        assert!(bound.lower() <= exact, "budget {budget}: {bound:?}");
        assert!(exact <= bound.upper(), "budget {budget}: {bound:?}");
    }
    // Support gap after one request, not the length of the current point.
    let first = gjk_distance_bound(&left, &right, 1).unwrap();
    let gap_bound = 6.2 / 4.2_f64.sqrt() - 1.0;
    assert!((first.lower() - gap_bound).abs() < 1e-12, "{first:?}");
}

#[test]
fn wide_interval_is_flagged_as_unresolved_separation() {
    let origin = sphere(0.0, 0.0, 0.0);
    for (other, budget) in [(sphere(3.0, 0.4, 0.2), 0), (sphere(0.5, 0.1, 0.0), 8)] {
        let bound = gjk_distance_bound(&origin, &other, budget).unwrap();
        assert!(matches!(bound, DistanceBound::Unresolved { .. }));
        assert!(bound.lower() <= 0.0 && 0.0 < bound.upper(), "{bound:?}");
    }
}

#[test]
fn large_shape_near_the_origin_stays_inside_the_interval() {
    let ball = |x: f64, y: f64, z: f64, radius: f64| Sphere {
        center: Mat {
            data: [[x], [y], [z]],
        },
        radius,
    };
    // Exact distances come from 50-digit decimal arithmetic.
    for (left, right, exact) in [
        (
            ball(-10000.671875, 0.0, 0.0, 10000.0),
            ball(0.375, 0.015625, -0.01171875, 0.0),
            1.046_875_019_071_489_8,
        ),
        (
            ball(-100.6875, 0.0, 0.0, 100.0),
            ball(0.328125, 0.00390625, -0.00390625, 0.0),
            1.015_625_151_053_750_9,
        ),
    ] {
        for budget in [1, 2, 4, 8, 64] {
            let bound = gjk_distance_bound(&left, &right, budget).unwrap();
            assert!(bound.lower() <= exact, "budget {budget}: {bound:?}");
            assert!(exact <= bound.upper(), "budget {budget}: {bound:?}");
            assert!(bound.lower() <= bound.upper(), "budget {budget}: {bound:?}");
        }
    }
}
