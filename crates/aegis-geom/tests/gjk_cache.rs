//! Warm-started distance queries compared with cold ones.

use aegis_geom::{gjk_distance, GjkCache, GjkOutcome, OrientedBox, Sphere};
use aegis_geom::{SupportError, SupportWitness, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};
use std::cell::Cell;

/// Shape wrapper counting the support requests made to it.
struct Counted<S>(S, Cell<usize>);

impl<S: SupportWitnessMap> SupportWitnessMap for Counted<S> {
    fn support_witness(&self, direction: &ColVec<3>) -> Result<SupportWitness, SupportError> {
        self.1.set(self.1.get() + 1);
        self.0.support_witness(direction)
    }
}

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn sphere(center: ColVec<3>) -> Counted<Sphere> {
    Counted(
        Sphere {
            center,
            radius: 1.0,
        },
        Cell::new(0),
    )
}

#[test]
fn second_query_of_the_same_pair_makes_fewer_requests() {
    let left = sphere(vec3(0.0, 0.0, 0.0));
    let right = sphere(vec3(3.0, 4.0, 0.0));
    let mut cache = GjkCache::default();
    let mut requests = |right_id: u64| {
        left.1.set(0);
        right.1.set(0);
        let outcome = cache.distance((1, &left), (right_id, &right), 64, 1e-9);
        let Ok(GjkOutcome::Separated { distance, .. }) = outcome else {
            panic!("spheres are apart: {outcome:?}");
        };
        assert!((distance - 3.0).abs() < 1e-8, "{distance}");
        assert_eq!(left.1.get(), right.1.get());
        left.1.get()
    };
    let cold = requests(2);
    let warm = requests(2);
    assert!(warm < cold, "warm {warm}, cold {cold}");
    assert_eq!(warm, 2);
    assert_eq!(requests(3), cold);
}

/// Unit box turned about z and then x, moved to `center`.
fn turned_box(center: ColVec<3>, yaw: f64, roll: f64) -> OrientedBox {
    let ((s, c), (t, d)) = (yaw.sin_cos(), roll.sin_cos());
    OrientedBox {
        center,
        axes: Mat {
            data: [[c, -s, 0.0], [d * s, d * c, -t], [t * s, t * c, d]],
        },
        half_extents: [0.5; 3],
    }
}

#[test]
fn moving_box_matches_the_cold_query_at_every_step() {
    let fixed = turned_box(vec3(0.0, 0.0, 0.0), 0.0, 0.0);
    let mut cache = GjkCache::default();
    for step in 0..100 {
        let t = f64::from(step) * 0.01;
        let center = vec3(2.0 + t, 1.5 - 2.0 * t, 0.3 + t);
        let moving = turned_box(center, 0.2 + 2.0 * t, 0.1 + t);
        let cold = gjk_distance(&fixed, &moving, 64);
        let warm = cache.distance((1, &fixed), (2, &moving), 64, 1e-9);
        match (warm, cold) {
            (
                Ok(GjkOutcome::Separated { distance: a, .. }),
                Ok(GjkOutcome::Separated { distance: b, .. }),
            ) => assert!((a - b).abs() <= 1e-8, "step {step}: {a} {b}"),
            (a, b) => panic!("step {step}: {a:?} {b:?}"),
        }
    }
}

#[test]
fn non_finite_center_returns_the_cold_error_and_clears_the_cache() {
    let left = sphere(vec3(0.0, 0.0, 0.0));
    let right = sphere(vec3(3.0, 4.0, 0.0));
    let broken = sphere(vec3(f64::NAN, 4.0, 0.0));
    let mut cache = GjkCache::default();
    let mut query = |other: &Counted<Sphere>| {
        left.1.set(0);
        let outcome = cache.distance((1, &left), (2, other), 64, 1e-9);
        (outcome, left.1.get())
    };
    let cold = query(&right);
    assert_eq!(query(&broken).0, gjk_distance(&left, &broken, 64));
    assert!(query(&broken).0.is_err());
    assert_eq!(query(&right), cold);
}

/// One cached query under left identity 1: its outcome and its request count.
fn counted_query(
    cache: &mut GjkCache,
    left: &Counted<Sphere>,
    right_id: u64,
    right: &Counted<Sphere>,
) -> (GjkOutcome, usize) {
    left.1.set(0);
    right.1.set(0);
    let outcome = cache.distance((1, left), (right_id, right), 64, 1e-9);
    (outcome.expect("finite spheres"), left.1.get())
}

#[test]
fn changed_left_identity_starts_cold() {
    let left = sphere(vec3(0.0, 0.0, 0.0));
    let right = sphere(vec3(3.0, 4.0, 0.0));
    let mut cache = GjkCache::default();
    let (_, cold) = counted_query(&mut cache, &left, 2, &right);
    left.1.set(0);
    right.1.set(0);
    let outcome = cache.distance((3, &left), (2, &right), 64, 1e-9);
    assert!(matches!(outcome, Ok(GjkOutcome::Separated { .. })));
    assert_eq!((left.1.get(), right.1.get()), (cold, cold));
}

#[test]
fn result_that_is_not_separated_clears_the_entry() {
    let left = sphere(vec3(0.0, 0.0, 0.0));
    let right = sphere(vec3(3.0, 4.0, 0.0));
    let overlapping = sphere(vec3(1.0, 0.0, 0.0));
    let mut cache = GjkCache::default();
    let (_, cold) = counted_query(&mut cache, &left, 2, &right);
    let (outcome, _) = counted_query(&mut cache, &left, 2, &overlapping);
    assert!(!matches!(outcome, GjkOutcome::Separated { .. }));
    let (outcome, requests) = counted_query(&mut cache, &left, 2, &right);
    assert!(matches!(outcome, GjkOutcome::Separated { .. }));
    assert_eq!(requests, cold);
}
