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
