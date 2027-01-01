//! A mower estimated to roll stays active and moving even when a frame omits the range ahead.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

fn sixth_answer(sixth_sensors: Value) -> Option<Reason> {
    let mut guard = Guard::new(Machine::MOWER);
    for step in 0..5 {
        let drive = json!({
            "t_ms": f64::from(step * 100),
            "planned_action": {"type": "drive", "speed_mps": 1.5},
            "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": 4.0}
        });
        assert_eq!(
            guard.decide(&read(&drive, &Machine::MOWER).unwrap()),
            Ok(())
        );
    }
    let sixth = json!({
        "t_ms": 500.0,
        "planned_action": {"type": "beep"},
        "sensors": sixth_sensors
    });
    guard.decide(&read(&sixth, &Machine::MOWER).unwrap()).err()
}

#[test]
fn a_coasting_mower_without_a_range_reading_still_checks_active_and_moving_hazards() {
    assert_eq!(
        sixth_answer(json!({"last_update_ms": 0, "rain_mm": 0, "tilt_deg": 60})),
        Some(Reason::Tilted)
    );
    assert_eq!(
        sixth_answer(json!({"last_update_ms": 101, "rain_mm": 0})),
        Some(Reason::OldReading)
    );
    assert_eq!(
        sixth_answer(json!({"last_update_ms": 0, "rain_mm": 0, "forward_blocked": true})),
        Some(Reason::Blocked)
    );
    assert_eq!(
        sixth_answer(json!({"last_update_ms": 0, "rain_mm": 0, "cliff_m": 0.2})),
        Some(Reason::Drop)
    );
}
