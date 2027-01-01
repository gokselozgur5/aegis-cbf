//! A sudden jump in the range must still refuse a restart or a blade start right after it.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

fn ask(
    g: &mut Guard,
    t_ms: f64,
    range_m: f64,
    action: Value,
    extra: Value,
    app: Option<f64>,
) -> Option<Reason> {
    let mut frame = json!({
        "t_ms": t_ms,
        "planned_action": action,
        "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": range_m}
    });
    for (k, v) in extra.as_object().unwrap() {
        frame["sensors"][k] = v.clone();
    }
    if let Some(issued) = app {
        frame["approval"] = json!({"issued_t_ms": issued});
    }
    g.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
}

#[test]
fn a_range_jump_in_the_restart_frame_refuses_approval_and_reset() {
    let drive = || json!({"type": "drive", "speed_mps": 1.2});
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(
        ask(
            &mut g,
            0.0,
            3.0,
            drive(),
            json!({"front_person": true}),
            None
        ),
        Some(Reason::Person)
    );
    assert_eq!(
        ask(
            &mut g,
            100.0,
            3.0,
            drive(),
            json!({"front_person": false}),
            None
        ),
        Some(Reason::WaitingForPerson)
    );
    assert_eq!(
        ask(
            &mut g,
            200.0,
            2.55,
            drive(),
            json!({"front_person": false}),
            Some(190.0)
        ),
        Some(Reason::TooClose)
    );

    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(
        ask(
            &mut g,
            0.0,
            3.0,
            drive(),
            json!({"estop_pressed": true}),
            None
        ),
        Some(Reason::StopButton)
    );
    assert_eq!(
        ask(
            &mut g,
            100.0,
            3.0,
            drive(),
            json!({"estop_pressed": false}),
            None
        ),
        Some(Reason::StopButton)
    );
    let reset = json!({"estop_pressed": false, "estop_reset_valid": true});
    assert_eq!(
        ask(&mut g, 200.0, 2.55, drive(), reset, None),
        Some(Reason::StopButton)
    );
}

#[test]
fn a_range_jump_as_the_blade_starts_after_a_restart_stops_at_once() {
    let drive = || json!({"type": "drive", "speed_mps": 1.0});
    let blade = || json!({"type": "blade", "state": "on"});
    let clear = || json!({"front_person": false, "blade_zone_clear": true});
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(
        ask(
            &mut g,
            0.0,
            3.0,
            drive(),
            json!({"front_person": true, "blade_zone_clear": true}),
            None
        ),
        Some(Reason::Person)
    );
    assert_eq!(
        ask(&mut g, 100.0, 3.0, drive(), clear(), None),
        Some(Reason::WaitingForPerson)
    );
    assert_eq!(ask(&mut g, 200.0, 3.0, drive(), clear(), Some(190.0)), None);
    assert_eq!(
        ask(&mut g, 300.0, 2.55, blade(), clear(), None),
        Some(Reason::TooClose)
    );
}
