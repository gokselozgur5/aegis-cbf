//! Warm-started distance queries compared with cold ones.

use aegis_geom::{GjkCache, GjkOutcome, Sphere};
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
