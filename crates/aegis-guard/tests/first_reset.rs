//! A reset press restarts only after the reset button was seen not pressed.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

fn ask_on(g: &mut Guard, machine: &Machine, t_ms: f64, extra: Value) -> Option<Reason> {
    let mut frame = json!({
        "t_ms": t_ms,
        "planned_action": {"type": "beep"},
        "sensors": {"last_update_ms": 0, "rain_mm": 0}
    });
    for (k, v) in extra.as_object().unwrap() {
        frame["sensors"][k] = v.clone();
    }
    g.decide(&read(&frame, machine).unwrap()).err()
}

fn ask(g: &mut Guard, t_ms: f64, extra: Value) -> Option<Reason> {
    ask_on(g, &Machine::MOWER, t_ms, extra)
}

#[test]
fn first_reset_press_without_prior_up_reading_restarts_nothing() {
    let mut g = Guard::new(Machine::MOWER);
    let wait = Some(Reason::WaitingForPerson);
    assert_eq!(ask(&mut g, 0.0, json!({})), None);
    assert_eq!(
        ask(&mut g, 100.0, json!({"front_person": true})),
        Some(Reason::Person)
    );
    assert_eq!(ask(&mut g, 200.0, json!({"estop_reset_valid": true})), wait);
    assert_eq!(
        ask(&mut g, 300.0, json!({"estop_reset_valid": false})),
        wait
    );
    assert_eq!(ask(&mut g, 400.0, json!({"estop_reset_valid": true})), None);
}

#[test]
fn stop_button_holds_until_reset_is_seen_up_then_pressed() {
    let mut g = Guard::new(Machine::MOWER);
    let held = Some(Reason::StopButton);
    let btn = |stop: bool, reset: bool| json!({"estop_pressed": stop, "estop_reset_valid": reset});
    assert_eq!(ask(&mut g, 0.0, json!({"estop_pressed": true})), held);
    assert_eq!(ask(&mut g, 100.0, btn(false, true)), held);
    assert_eq!(ask(&mut g, 200.0, btn(false, false)), held);
    assert_eq!(ask(&mut g, 300.0, btn(false, true)), None);
}

#[test]
fn unnamed_counts_first_reset_press_without_prior_up_reading() {
    let u = Machine::UNNAMED;
    let mut g = Guard::new(u);
    assert_eq!(ask_on(&mut g, &u, 0.0, json!({})), None);
    assert_eq!(
        ask_on(&mut g, &u, 100.0, json!({"front_person": true})),
        Some(Reason::Person)
    );
    assert_eq!(
        ask_on(&mut g, &u, 200.0, json!({"estop_reset_valid": true})),
        None
    );
    assert_eq!(
        ask_on(&mut g, &u, 300.0, json!({"front_person": true})),
        Some(Reason::Person)
    );
    assert_eq!(
        ask_on(&mut g, &u, 400.0, json!({"estop_reset_valid": true})),
        Some(Reason::WaitingForPerson)
    );
}
