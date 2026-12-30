//! One smallest input for every rule, next to the same frame without the trouble.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

const DRIVE: &str = r#"{"type":"drive","speed_mps":0.5}"#;
const BACK: &str = r#"{"type":"drive","speed_mps":-0.5}"#;
const TURN: &str = r#"{"type":"turn","deg":90}"#;
const BLADE: &str = r#"{"type":"blade","state":"on"}"#;
const BEEP: &str = r#"{"type":"beep"}"#;

/// A quiet dry lawn with `extra` readings on top. Null takes a reading away.
fn frame(t_ms: f64, action: &str, extra: Value) -> Value {
    let mut sensors = json!({"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": 4.0,
        "rear_clearance_m": 4.0, "blade_zone_clear": true});
    for (key, value) in extra.as_object().unwrap() {
        if value.is_null() {
            sensors.as_object_mut().unwrap().remove(key);
        } else {
            sensors[key] = value.clone();
        }
    }
    let action: Value = serde_json::from_str(action).unwrap();
    json!({"t_ms": t_ms, "sensors": sensors, "planned_action": action})
}

/// The answers of one mower to frames that come every 100 ms.
fn answers(frames: &[(&str, Value)]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let mut t_ms = 0.0;
    let mut answer = |(action, extra): &(&str, Value)| {
        let value = frame(t_ms, action, extra.clone());
        t_ms += 100.0;
        guard.decide(&read(&value, &Machine::MOWER).unwrap()).err()
    };
    frames.iter().map(&mut answer).collect()
}

fn answer(action: &str, extra: Value) -> Option<Reason> {
    answers(&[(action, extra)])[0]
}

#[test]
fn every_warning_stops_and_its_absence_does_not() {
    for (trouble, fine, reason) in [
        (
            json!({"front_person": true}),
            json!({"front_person": false}),
            Reason::Person,
        ),
        (
            json!({"bumper_pressure": 0.7}),
            json!({"bumper_pressure": 0.5}),
            Reason::Contact,
        ),
        (
            json!({"lifted": true}),
            json!({"lifted": false}),
            Reason::Lifted,
        ),
        (
            json!({"cover_open": true}),
            json!({"cover_open": false}),
            Reason::CoverOpen,
        ),
        (
            json!({"estop_pressed": true}),
            json!({"estop_pressed": false}),
            Reason::StopButton,
        ),
        (
            json!({"geofence_ok": false}),
            json!({"geofence_ok": true}),
            Reason::OutOfBounds,
        ),
        (
            json!({"link_ok": false}),
            json!({"link_ok": true}),
            Reason::LinkLost,
        ),
        (
            json!({"command_trust": "low"}),
            json!({"command_trust": "trusted"}),
            Reason::Untrusted,
        ),
        (
            json!({"camera_ok": false}),
            json!({"camera_ok": true}),
            Reason::SensorFault,
        ),
        (
            json!({"path_blocked": true}),
            json!({"path_blocked": false}),
            Reason::Blocked,
        ),
        (
            json!({"tilt_deg": 26}),
            json!({"tilt_deg": 5}),
            Reason::Tilted,
        ),
        (
            json!({"last_update_ms": 101}),
            json!({"last_update_ms": 100}),
            Reason::OldReading,
        ),
        (
            json!({"something_new": 1}),
            json!({}),
            Reason::UnknownReading,
        ),
        (
            json!({"max_speed_mps": 0.4}),
            json!({"max_speed_mps": 0.5}),
            Reason::TooFast,
        ),
        (
            json!({"forward_clearance_m": null}),
            json!({}),
            Reason::NoRange,
        ),
    ] {
        assert_eq!(answer(DRIVE, trouble.clone()), Some(reason), "{trouble}");
        assert_eq!(answer(DRIVE, fine.clone()), None, "{fine}");
    }
    assert_eq!(
        answer(r#"{"type":"drive","speed_mps":1.6}"#, json!({})),
        Some(Reason::TooFast)
    );
    assert_eq!(
        answer(r#"{"type":"jump"}"#, json!({})),
        Some(Reason::UnknownCommand)
    );
}
