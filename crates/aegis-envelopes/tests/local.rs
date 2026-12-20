use aegis_envelopes::local::{advance, decide, snapshot, Body, DecisionStatus, LocalConfig};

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
fn applies_local_constraints_to_one_snapshot_before_advancing() {
    let snap = snapshot::<4>(&[body(1, -1.0, 1.0), body(2, 1.0, -1.0), body(3, 0.0, 0.0)]).unwrap();
    let frozen = snap;
    let decisions = decide::<4, 12>(&snap, &[0, 1, 2], config()).unwrap();
    assert_eq!(snap, frozen);
    let next = advance(&snap, &decisions, config().dt).unwrap();
    assert_eq!(snap, frozen);
    for index in 0..3 {
        let before = frozen.body(index).unwrap();
        let decision = decisions.decision(index).unwrap();
        let after = next.body(index).unwrap();
        assert_eq!(decision.status, DecisionStatus::Feasible);
        assert_eq!(after.velocity, decision.command);
        let dt = config().dt;
        let expected = [
            before.position[0] + decision.command[0] * dt,
            before.position[1] + decision.command[1] * dt,
            before.position[2] + decision.command[2] * dt,
        ];
        assert_eq!(after.position, expected);
    }
}
