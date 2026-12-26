use aegis_geom::{gjk_distance, GjkOutcome, GjkStop, OrientedBox, Sphere};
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
