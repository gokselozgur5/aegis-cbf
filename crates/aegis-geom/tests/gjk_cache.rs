//! Warm-started distance queries compared with cold ones.

use aegis_geom::Sphere;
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
