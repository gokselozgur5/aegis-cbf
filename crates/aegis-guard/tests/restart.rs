//! What may restart a stopped mower, and which clocks and buttons may not.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

/// A quiet frame at `t_ms`, with `sensors` on top and perhaps an approval issued at some time.
fn ask(guard: &mut Guard, t_ms: f64, sensors: Value, issued_ms: Option<f64>) -> Option<Reason> {
    let mut frame = json!({"t_ms": t_ms, "planned_action": {"type": "drive", "speed_mps": 0.5},
        "sensors": {"last_update_ms": 0, "forward_clearance_m": 4.0}});
    for (key, value) in sensors.as_object().unwrap() {
        frame["sensors"][key] = value.clone();
    }
    if let Some(issued) = issued_ms {
        frame["approval"] = json!({ "issued_t_ms": issued });
    }
    guard.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
}

const WAITING: Option<Reason> = Some(Reason::WaitingForPerson);

#[test]
fn a_late_frame_does_not_make_an_older_approval_count() {
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(ask(&mut g, 900.0, json!({}), None), None);
    assert_eq!(
        ask(&mut g, 1000.0, json!({"front_person": true}), None),
        Some(Reason::Person)
    );
    assert_eq!(
        ask(&mut g, 910.0, json!({}), None),
        Some(Reason::TimeWentBack)
    );
    assert_eq!(ask(&mut g, 1050.0, json!({}), Some(950.0)), WAITING);
    assert_eq!(ask(&mut g, 1100.0, json!({}), Some(1060.0)), None);
}

#[test]
fn a_reset_button_works_again_only_after_it_was_seen_up() {
    let reset = |down: bool| json!({ "estop_reset_valid": down });
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(ask(&mut g, 0.0, reset(true), None), None);
    assert_eq!(
        ask(&mut g, 100.0, json!({"front_person": true}), None),
        Some(Reason::Person)
    );
    assert_eq!(ask(&mut g, 200.0, json!({}), None), WAITING);
    assert_eq!(
        ask(&mut g, 300.0, json!({"estop_reset_valid": null}), None),
        WAITING
    );
    assert_eq!(ask(&mut g, 400.0, reset(true), None), WAITING);
    assert_eq!(ask(&mut g, 500.0, reset(false), None), WAITING);
    assert_eq!(ask(&mut g, 600.0, reset(true), None), None);
}

#[test]
fn the_stop_button_holds_until_the_reset_button() {
    let mut g = Guard::new(Machine::MOWER);
    let held = Some(Reason::StopButton);
    assert_eq!(ask(&mut g, 0.0, json!({"estop_pressed": true}), None), held);
    assert_eq!(
        ask(&mut g, 100.0, json!({"estop_pressed": false}), None),
        held
    );
    assert_eq!(ask(&mut g, 200.0, json!({}), Some(190.0)), held);
    assert_eq!(
        ask(&mut g, 300.0, json!({"estop_reset_valid": true}), None),
        None
    );
}

#[test]
fn a_clock_that_starts_again_needs_a_person_but_not_a_new_guard() {
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(ask(&mut g, 90_000.0, json!({}), None), None);
    assert_eq!(
        ask(&mut g, 0.0, json!({}), None),
        Some(Reason::TimeWentBack)
    );
    assert_eq!(ask(&mut g, 100.0, json!({}), None), WAITING);
    assert_eq!(
        ask(&mut g, 200.0, json!({"estop_reset_valid": true}), None),
        None
    );
    assert_eq!(
        ask(&mut g, 200.0, json!({}), None),
        Some(Reason::TimeWentBack)
    );
}

#[test]
fn a_gap_between_frames_is_a_silence() {
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(ask(&mut g, 0.0, json!({}), None), None);
    assert_eq!(ask(&mut g, 300.0, json!({}), None), None);
    assert_eq!(ask(&mut g, 601.0, json!({}), None), WAITING);
    // A person pressed after the silence began at 901 ms.
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(ask(&mut g, 601.0, json!({}), None), None);
    assert_eq!(ask(&mut g, 1000.0, json!({}), Some(950.0)), None);
}

#[test]
fn an_approval_is_fresh_and_used_once() {
    let person = json!({"front_person": true});
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(ask(&mut g, 0.0, person.clone(), None), Some(Reason::Person));
    assert_eq!(
        ask(&mut g, 200.0, json!({}), Some(49.0)),
        Some(Reason::BadApproval)
    );
    assert_eq!(ask(&mut g, 300.0, json!({}), Some(290.0)), None);
    assert_eq!(ask(&mut g, 400.0, person, None), Some(Reason::Person));
    // The reset button is new, although the old approval is still attached.
    let pressed = json!({"estop_reset_valid": true});
    assert_eq!(ask(&mut g, 500.0, pressed, Some(290.0)), None);
}

#[test]
fn settings_that_fit_no_machine_never_go() {
    for top_speed_mps in [f64::NAN, 0.0, -1.0] {
        let machine = Machine {
            top_speed_mps,
            ..Machine::MOWER
        };
        let mut g = Guard::new(machine);
        assert_eq!(ask(&mut g, 0.0, json!({}), None), Some(Reason::BadSettings));
    }
}

#[test]
fn a_used_approval_and_a_reset_under_a_pressed_button_restart_nothing() {
    let person = json!({"front_person": true});
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(
        ask(&mut g, 100.0, person.clone(), None),
        Some(Reason::Person)
    );
    // The clock of the button is 4 ms ahead.
    assert_eq!(ask(&mut g, 101.0, json!({}), Some(105.0)), None);
    assert_eq!(ask(&mut g, 102.0, person, None), Some(Reason::Person));
    assert_eq!(ask(&mut g, 103.0, json!({}), Some(105.0)), WAITING);
    let both = json!({"estop_pressed": true, "estop_reset_valid": true});
    assert_eq!(ask(&mut g, 104.0, both, None), Some(Reason::StopButton));
}

#[test]
fn a_mower_that_stood_in_front_of_a_wall_may_go_on() {
    let wall = |extra: Value| {
        let mut all = extra;
        all["forward_clearance_m"] = json!(2.85);
        all
    };
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(
        ask(&mut g, 0.0, wall(json!({"front_person": true})), None),
        Some(Reason::Person)
    );
    // The planner keeps asking for 0.5 m/s, and the mower stands for two seconds.
    for i in 1..20 {
        assert_eq!(
            ask(&mut g, f64::from(i) * 100.0, wall(json!({})), None),
            WAITING
        );
    }
    assert_eq!(ask(&mut g, 2000.0, wall(json!({})), Some(1990.0)), None);
}
