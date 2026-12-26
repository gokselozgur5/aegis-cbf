use aegis_envelopes::cones::{evaluate, ConeEvaluation, ConeStatus};

type Vector = [f64; 3];
// Position and velocity of one body.
type State = (Vector, Vector);

const A: State = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
const B: State = ([10.0, 1.0, 0.0], [0.0, 0.0, 0.0]);

fn relative(from: State, to: State) -> ConeEvaluation {
    let position = std::array::from_fn(|k| to.0[k] - from.0[k]);
    let velocity = std::array::from_fn(|k| to.1[k] - from.1[k]);
    evaluate(position, velocity, 2.0).unwrap()
}

// Adds a common velocity, then rotates by 90 degrees about z.
fn transform((position, velocity): State) -> State {
    let offset = [3.0, -2.0, 5.0];
    let rotate = |[x, y, z]: Vector| [-y, x, z];
    let shifted = std::array::from_fn(|k| velocity[k] + offset[k]);
    (rotate(position), rotate(shifted))
}

// Closest approach: time 10 at (0, 1, 0), margin 1 - 2 * 2.
fn assert_expected(actual: ConeEvaluation) {
    assert_eq!(actual.status, ConeStatus::Moving);
    let values = [actual.time, actual.distance_squared, actual.margin];
    for (value, expected) in values.into_iter().zip([10.0, 1.0, -3.0]) {
        assert!((value - expected).abs() <= 1e-12, "{actual:?}");
    }
}

#[test]
fn common_offset_rotation_and_reversal_keep_the_cone_decision() {
    assert_expected(relative(A, B));
    assert_expected(relative(transform(A), transform(B)));
    assert_expected(relative(B, A));
    assert_expected(relative(transform(B), transform(A)));
}
