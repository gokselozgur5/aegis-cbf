//! An approval that carries an unknown field must be refused and restart nothing.

use aegis_guard::{json::read, Frame, Guard, Machine, Reason};
use serde_json::{json, Value};

fn step(t_ms: f64, person: bool, approval: Option<Value>) -> Frame {
    let mut f = json!({"t_ms": t_ms,
        "planned_action": {"type": "drive", "speed_mps": 0.5, "zone": "LAWN-A"},
        "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": 4.0}});
    if person {
        f["sensors"]["front_person"] = json!(true);
    }
    if let Some(a) = approval {
        f["approval"] = a;
    }
    read(&f, &Machine::MOWER).unwrap()
}

fn after_person(approval: Value) -> (Result<(), Reason>, Result<(), Reason>) {
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(g.decide(&step(0.0, true, None)), Err(Reason::Person));
    (
        g.decide(&step(100.0, false, Some(approval))),
        g.decide(&step(200.0, false, None)),
    )
}

#[test]
fn an_approval_with_an_unknown_field_is_refused() {
    assert_eq!(after_person(json!({"issued_t_ms": 90.0})), (Ok(()), Ok(())));
    let bad = (Err(Reason::BadApproval), Err(Reason::WaitingForPerson));
    let revoked = json!({"issued_t_ms": 90.0, "revoked": true});
    assert_eq!(after_person(revoked), bad);
    let extra = json!({"issued_t_ms": 90.0, "extra": null});
    assert_eq!(after_person(extra), bad);
    let wait = (Err(Reason::WaitingForPerson), Err(Reason::WaitingForPerson));
    let phone = json!({"issued_t_ms": 90.0, "source": "phone"});
    assert_eq!(after_person(phone), wait);
    let known = json!({"token_id": "TOK-1", "issued_t_ms": 90.0, "expires_t_ms": 500.0,
        "action": "drive", "target": "LAWN-A", "source": "machine"});
    assert_eq!(after_person(known), (Ok(()), Ok(())));
}
