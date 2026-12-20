use aegis_envelopes::local::{
    advance, decide, snapshot, Body, DecisionStatus, LocalConfig, LocalError,
};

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

#[test]
fn processing_order_is_invariant_and_infeasible_decisions_are_exposed() {
    let snap = snapshot::<4>(&[body(2, 1.0, -1.0), body(1, -1.0, 1.0), body(3, 0.0, 0.5)]).unwrap();
    let forward = decide::<4, 12>(&snap, &[0, 1, 2], config()).unwrap();
    let reverse = decide::<4, 12>(&snap, &[2, 0, 1], config()).unwrap();
    assert_eq!(forward, reverse);

    let tight = LocalConfig {
        radius: 1.0,
        lower: [-0.01; 3],
        upper: [0.01; 3],
        ..config()
    };
    let overlap = snapshot::<2>(&[body(1, 0.0, 0.0), body(2, 0.1, 0.0)]).unwrap();
    let decisions = decide::<2, 10>(&overlap, &[1, 0], tight).unwrap();
    assert_eq!(
        decisions.decision(0).unwrap().status,
        DecisionStatus::Infeasible
    );
    assert_eq!(
        decisions.decision(1).unwrap().status,
        DecisionStatus::Infeasible
    );
    assert_eq!(
        advance(&overlap, &decisions, tight.dt),
        Err(LocalError::InfeasibleDecision { id: 1 })
    );
}

#[test]
fn last_iteration_command_is_feasible_when_residuals_are_zero() {
    let snap = snapshot::<4>(&[body(1, -1.0, 1.0), body(2, 1.0, -1.0), body(3, 0.0, 0.0)]).unwrap();
    let one = LocalConfig {
        max_iter: 1,
        ..config()
    };
    let decisions = decide::<4, 12>(&snap, &[0, 1, 2], one).unwrap();
    assert_eq!(decisions.decision(0).unwrap().command, [0.1875, 0.0, 0.0]);
    assert_eq!(decisions.decision(1).unwrap().command, [-0.1875, 0.0, 0.0]);
    assert_eq!(decisions.decision(2).unwrap().command, [0.0, 0.0, 0.0]);
    for index in 0..3 {
        assert_eq!(
            decisions.decision(index).unwrap().status,
            DecisionStatus::Feasible
        );
    }
    let next = advance(&snap, &decisions, one.dt).unwrap();
    assert_eq!(next.body(0).unwrap().position[0], -0.98125);
    assert_eq!(next.body(1).unwrap().position[0], 0.98125);
    assert_eq!(next.body(2).unwrap().position[0], 0.0);
}
