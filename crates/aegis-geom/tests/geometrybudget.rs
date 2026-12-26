use aegis_geom::{gjk_distance, gjk_distance_bound, DistanceBound, GjkOutcome, GjkStop};
use aegis_geom::{OrientedBox, Sphere, SupportError, SupportWitness, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};
use std::cell::Cell;

/// Forwards to a shape and counts the support requests it receives.
struct Counted<S>(S, Cell<usize>);

impl<S: SupportWitnessMap> SupportWitnessMap for Counted<S> {
    fn support_witness(&self, direction: &ColVec<3>) -> Result<SupportWitness, SupportError> {
        self.1.set(self.1.get() + 1);
        self.0.support_witness(direction)
    }
}

fn unit_box(x: f64) -> OrientedBox {
    OrientedBox {
        center: Mat {
            data: [[x], [0.0], [0.0]],
        },
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    }
}

fn unit_sphere(x: f64) -> Sphere {
    Sphere {
        center: Mat {
            data: [[x], [0.0], [0.0]],
        },
        radius: 1.0,
    }
}

#[test]
fn zero_iterations_ask_each_shape_once() {
    let left = Counted(unit_box(0.0), Cell::new(0));
    let right = Counted(unit_sphere(1.5), Cell::new(0));
    let outcome = gjk_distance(&left, &right, 0);
    let limit = GjkOutcome::Unresolved(GjkStop::IterationLimit);
    assert_eq!(outcome, Ok(limit));
    assert_eq!((left.1.get(), right.1.get()), (1, 1));
}

type Status = fn(&GjkOutcome) -> bool;

fn assert_within_budget<R: SupportWitnessMap + Copy>(
    name: &str,
    other: R,
    cases: [(usize, Status); 3],
) {
    for (max_iter, expected) in cases {
        let left = Counted(unit_box(0.0), Cell::new(0));
        let right = Counted(other, Cell::new(0));
        let outcome = gjk_distance(&left, &right, max_iter);
        let calls = (left.1.get(), right.1.get());
        assert!(
            matches!(&outcome, Ok(status) if expected(status))
                && calls.0.max(calls.1) <= max_iter + 1,
            "{name}, max_iter {max_iter}: {calls:?} calls, {outcome:?}"
        );
    }
}

#[test]
fn near_touching_pair_stays_within_the_support_budget() {
    let limit: Status = |o| *o == GjkOutcome::Unresolved(GjkStop::IterationLimit);
    let touching: Status = |o| matches!(o, GjkOutcome::Touching { .. });
    let cases = [(1, limit), (8, touching), (64, touching)];
    assert_within_budget("gap 1e-12", unit_sphere(1.5 + 1e-12), cases);
}

#[test]
fn repeated_vertex_pair_stays_within_the_support_budget() {
    // The gap rounds to slightly more than the touching threshold.
    let apart: Status = |o| matches!(o, GjkOutcome::Separated { .. });
    let cases = [(1, apart), (8, apart), (64, apart)];
    assert_within_budget("box faces", unit_box(1.0 + 1e-9), cases);
}

#[test]
fn distance_bound_adds_six_fixed_requests() {
    for max_iter in [0, 1, 8, 64] {
        let left = Counted(unit_box(0.0), Cell::new(0));
        let right = Counted(unit_sphere(1.5), Cell::new(0));
        let bound = gjk_distance_bound(&left, &right, max_iter);
        let calls = (left.1.get(), right.1.get());
        assert!(
            matches!(bound, Ok(DistanceBound::Unresolved { .. }))
                && calls.0.max(calls.1) <= max_iter + 7
                && calls.0.min(calls.1) >= 7,
            "exact contact, max_iter {max_iter}: {calls:?} calls, {bound:?}"
        );
    }
}
