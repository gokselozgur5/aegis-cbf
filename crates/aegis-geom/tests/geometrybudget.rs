use aegis_geom::{epa_penetration, EpaOutcome, EpaStop};
use aegis_geom::{gjk_distance, gjk_distance_bound, DistanceBound, GjkOutcome, GjkStop};
use aegis_geom::{OrientedBox, Polytope, PolytopeError, Sphere};
use aegis_geom::{SupportError, SupportWitness, SupportWitnessMap};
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

/// Grows a tetrahedron by four outside points, counting faces after each step.
fn grow<const F: usize>(steps: usize) -> Polytope<8, F> {
    let at = |signs: [f64; 3], size: f64| Mat {
        data: signs.map(|sign| [sign * size]),
    };
    let start = [[1., 1., 1.], [1., -1., -1.], [-1., 1., -1.], [-1., -1., 1.]];
    let added = [[-1., -1., -1.], [1., 1., -1.], [1., -1., 1.], [-1., 1., 1.]];
    let mut body = Polytope::<8, F>::from_tetrahedron(start.map(|signs| at(signs, 1.0))).unwrap();
    for (step, signs) in added.into_iter().take(steps).enumerate() {
        let point = at(signs, 1.5);
        assert_eq!(body.expand(point), Ok(()), "step {step}: {point:?}");
        let counts = (body.vertices().len(), body.faces().len());
        assert_eq!(counts, (step + 5, 2 * step + 6), "step {step}: {point:?}");
    }
    body
}

fn assert_refused<const V: usize, const F: usize>(
    mut body: Polytope<V, F>,
    point: [f64; 3],
    error: PolytopeError,
) {
    let before = body;
    let point = Mat {
        data: point.map(|value| [value]),
    };
    assert_eq!(body.expand(point), Err(error), "{point:?}");
    assert_eq!(body, before, "{point:?}");
}

#[test]
fn expansions_fill_the_fixed_capacities_and_no_more() {
    let full = grow::<12>(4);
    assert_eq!((full.vertices().len(), full.faces().len()), (8, 12));
    assert_refused(full, [3.0, 0.0, 0.0], PolytopeError::VertexCapacity);
    // Ten face slots hold three steps; the fourth needs twelve.
    assert_refused(grow::<10>(3), [-1.5, 1.5, 1.5], PolytopeError::FaceCapacity);
}

/// Runs one penetration query and returns the requests each shape received.
fn penetrate<const V: usize, const F: usize, L, R>(
    left: L,
    right: R,
    max_iter: usize,
) -> (EpaOutcome, (usize, usize))
where
    L: SupportWitnessMap,
    R: SupportWitnessMap,
{
    let (left, right) = (Counted(left, Cell::new(0)), Counted(right, Cell::new(0)));
    let outcome = epa_penetration::<V, F, _, _>(&left, &right, max_iter).unwrap();
    (outcome, (left.1.get(), right.1.get()))
}

/// The support budget is 14 seed requests and one more per loop pass.
fn assert_stopped(
    (outcome, calls): (EpaOutcome, (usize, usize)),
    expected: EpaStop,
    requests: usize,
) {
    assert!(
        matches!(outcome, EpaOutcome::Unresolved { stop, .. } if stop == expected)
            && calls == (requests, requests),
        "{expected:?}: {calls:?} calls, {outcome:?}"
    );
}

#[test]
fn exhausted_penetration_asks_fourteen_seeds_and_one_step() {
    let (left, right) = (unit_sphere(0.0), unit_sphere(1.0));
    assert_stopped(
        penetrate::<64, 124, _, _>(left, right, 0),
        EpaStop::IterationLimit,
        15,
    );
    let outcome = penetrate::<4, 4, _, _>(left, right, 64);
    assert_stopped(outcome, EpaStop::Capacity, 15);
}

#[test]
fn penetration_stops_at_the_iteration_limit() {
    let (left, right) = (unit_sphere(0.0), unit_sphere(1.0));
    for max_iter in [1, 3, 5] {
        let outcome = penetrate::<64, 124, _, _>(left, right, max_iter);
        assert_stopped(outcome, EpaStop::IterationLimit, 15 + max_iter);
    }
}

#[test]
fn nearly_touching_boxes_penetrate_within_the_support_budget() {
    let right = unit_box(1.0 - 1e-12);
    let (outcome, calls) = penetrate::<64, 124, _, _>(unit_box(0.0), right, 64);
    assert!(
        matches!(outcome, EpaOutcome::Penetrating { depth, .. }
            if (depth - 1e-12).abs() <= 1e-14)
            && calls.0.max(calls.1) <= 14 + 64 + 1,
        "overlap 1e-12: {calls:?} calls, {outcome:?}"
    );
}

#[test]
fn flat_boxes_stop_after_the_seed_requests() {
    let flat = OrientedBox {
        half_extents: [0.5, 0.5, 0.0],
        ..unit_box(0.0)
    };
    let result = penetrate::<64, 124, _, _>(flat, flat, 64);
    assert_eq!(result, (EpaOutcome::NoVolume, (14, 14)));
}

#[test]
fn repeated_corners_are_refused_and_leave_the_cube_unchanged() {
    let at = |signs: [f64; 3]| Mat {
        data: signs.map(|sign| [sign]),
    };
    let start = [[1., 1., 1.], [1., -1., -1.], [-1., 1., -1.], [-1., -1., 1.]];
    let added = [[-1., -1., -1.], [1., 1., -1.], [1., -1., 1.], [-1., 1., 1.]];
    // Spare vertex slots, so a repeat is not answered by VertexCapacity.
    let mut body = Polytope::<16, 28>::from_tetrahedron(start.map(at)).unwrap();
    for (step, corner) in added.into_iter().enumerate() {
        assert_eq!(body.expand(at(corner)), Ok(()), "{corner:?}");
        assert_eq!(body.faces().len(), 2 * step + 6, "{corner:?}");
    }
    for corner in start.into_iter().chain(added) {
        assert_refused(body, corner, PolytopeError::PointNotOutside);
    }
}
