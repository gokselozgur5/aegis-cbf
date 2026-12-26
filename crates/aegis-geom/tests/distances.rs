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

fn cube(center: [f64; 3], half_extents: [f64; 3]) -> OrientedBox {
    OrientedBox {
        center: column(center),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents,
    }
}

fn ball(center: [f64; 3], radius: f64) -> Sphere {
    Sphere {
        center: column(center),
        radius,
    }
}

/// Closed form for an axis-aligned box and a sphere: clamp the center.
fn box_sphere_oracle(cube: &OrientedBox, ball: &Sphere) -> Answer {
    let (c, h, s) = (point(cube.center), cube.half_extents, point(ball.center));
    let near: [f64; 3] = core::array::from_fn(|i| s[i].clamp(c[i] - h[i], c[i] + h[i]));
    let to_center: [f64; 3] = core::array::from_fn(|i| s[i] - near[i]);
    let length = norm(to_center);
    let surface = core::array::from_fn(|i| s[i] - ball.radius * to_center[i] / length);
    (length - ball.radius, near, surface)
}

fn check(a: &impl SupportWitnessMap, b: &impl SupportWitnessMap, expected: Answer, input: &str) {
    let (distance, left, right) = measure(a, b, input);
    let error = (distance - expected.0).abs();
    assert!(
        error < BOUND,
        "{input}: {distance}, expected {}",
        expected.0
    );
    assert_near(left, expected.1, input);
    assert_near(right, expected.2, input);
}

