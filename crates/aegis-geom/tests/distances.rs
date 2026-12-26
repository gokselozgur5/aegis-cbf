//! GJK distance and witnesses against closed-form answers.

use aegis_geom::{gjk_distance, GjkOutcome, OrientedBox, Sphere, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};

/// Bound on the absolute distance error.
const BOUND: f64 = 1e-7;
/// Witnesses on a curved surface are less accurate than the distance, because
/// the distance changes only quadratically as a witness slides along it.
const WITNESS_BOUND: f64 = 1e-5;

fn column(p: [f64; 3]) -> ColVec<3> {
    Mat {
        data: p.map(|value| [value]),
    }
}

fn point(column: ColVec<3>) -> [f64; 3] {
    column.data.map(|[value]| value)
}

fn norm(p: [f64; 3]) -> f64 {
    p.iter().map(|value| value * value).sum::<f64>().sqrt()
}

fn assert_near(actual: [f64; 3], expected: [f64; 3], input: &str) {
    let error = norm(core::array::from_fn(|i| actual[i] - expected[i]));
    assert!(
        error < WITNESS_BOUND,
        "{input}: {actual:?}, expected {expected:?}"
    );
}

/// Distance, left witness and right witness of a separated pair.
type Answer = (f64, [f64; 3], [f64; 3]);

fn measure(a: &impl SupportWitnessMap, b: &impl SupportWitnessMap, input: &str) -> Answer {
    match gjk_distance(a, b, 64) {
        Ok(GjkOutcome::Separated {
            distance,
            left,
            right,
        }) => (distance, point(left), point(right)),
        other => panic!("{input}: expected separation, got {other:?}"),
    }
}
