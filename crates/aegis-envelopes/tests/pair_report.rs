use aegis_envelopes::local::{decide, snapshot, Body, LocalConfig};
use aegis_envelopes::pair_report::{report, PairFlag};

fn body(id: u32, x: f64, vx: f64) -> Body {
    Body {
        id,
        position: [x, 0.0, 0.0],
        velocity: [vx, 0.0, 0.0],
        weight: 1.0,
    }
}

fn config() -> LocalConfig {
    LocalConfig {
        radius: 0.5,
        alpha: 1.0,
        dt: 0.1,
        lower: [-2.0; 3],
        upper: [2.0; 3],
        max_iter: 32,
    }
}

#[test]
fn evaluates_both_accepted_inputs_against_one_shared_pre_step_snapshot() {
    let snap = snapshot::<4>(&[body(1, -1.0, 1.0), body(2, 1.0, -1.0), body(3, 0.0, 0.0)]).unwrap();
    let frozen = snap;
    let decisions = decide::<4, 12>(&snap, &[0, 1, 2], config()).unwrap();
    let reported = report::<4, 6>(&snap, &decisions, config()).unwrap();
    assert_eq!(snap, frozen);
    assert_eq!(reported.count(), 3);
    let pair = reported.pair(0).unwrap();
    assert_eq!((pair.i, pair.j), (1, 2));
    assert_eq!(pair.contribution_i, Some(1.125));
    assert_eq!(pair.contribution_j, Some(1.125));
    assert_eq!(pair.direct, 2.25);
    assert_eq!(pair.flag, PairFlag::Consistent);
    let next_delta = -0.98125 - 0.98125;
    assert_ne!(
        pair.direct,
        2.0 * next_delta * (0.1875 - (-0.1875)) + 3.60140625
    );
}
