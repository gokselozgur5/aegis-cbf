use aegis_envelopes::cones::{evaluate, ConeEvaluation, ConeStatus};
use aegis_envelopes::local::{Body, LocalConfig};
use aegis_envelopes::pair_report::{evaluate_pair, PairFlag};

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

// Identities order the report, so a reversed pair also exchanges them.
fn body(id: u32, (position, velocity): State, weight: f64) -> Body {
    Body {
        id,
        position,
        velocity,
        weight,
    }
}

#[test]
fn reversing_pair_order_swaps_the_contributions() {
    let config = LocalConfig {
        radius: 2.0,
        alpha: 1.0,
        dt: 0.1,
        lower: [-2.0; 3],
        upper: [2.0; 3],
        max_iter: 32,
    };
    let (ua, ub) = (Some([1.0, 0.0, 0.0]), Some([0.0, 1.0, 0.0]));
    let forward = evaluate_pair(body(1, A, 1.0), body(2, B, 3.0), ua, ub, config).unwrap();
    // Barrier 101 - 4 = 97, shared 1:3 between A and B.
    assert_eq!(forward.contribution_i, Some(4.25));
    assert_eq!(forward.contribution_j, Some(74.75));
    assert_eq!(forward.direct, 79.0);
    assert_eq!(forward.flag, PairFlag::Consistent);
    let reversed = evaluate_pair(body(1, B, 3.0), body(2, A, 1.0), ub, ua, config).unwrap();
    assert_eq!(reversed.contribution_i, forward.contribution_j);
    assert_eq!(reversed.contribution_j, forward.contribution_i);
    assert_eq!(reversed.direct, forward.direct);
    assert_eq!(reversed.flag, forward.flag);
    // Argument order alone does not matter: the report follows identities.
    let swapped = evaluate_pair(body(2, B, 3.0), body(1, A, 1.0), ub, ua, config).unwrap();
    assert_eq!(swapped, forward);
}
