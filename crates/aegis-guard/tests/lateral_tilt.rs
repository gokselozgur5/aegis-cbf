//! While a slope is reported, lateral tilt below the tilt limit leaves steepness and grip alone.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

fn ask(
    machine: Machine,
    slope_deg: f64,
    tilt_deg: f64,
    speed_mps: f64,
    gap_m: f64,
) -> Option<Reason> {
    let value = json!({
        "t_ms": 0.0,
        "planned_action": {"type": "drive", "speed_mps": speed_mps},
        "sensors": {
            "last_update_ms": 0,
            "rain_mm": 0,
            "slope_deg": slope_deg,
            "tilt_deg": tilt_deg,
            "forward_clearance_m": gap_m
        }
    });
    Guard::new(machine)
        .decide(&read(&value, &machine).unwrap())
        .err()
}

#[test]
fn lateral_tilt_below_the_limit_is_not_too_steep_when_slope_is_reported() {
    assert_eq!(ask(Machine::MOWER, 0.0, 24.0, 1.5, 4.0), None);
    assert_eq!(ask(Machine::MOWER, -3.0, 20.0, 0.3, 4.0), None);
    assert_eq!(ask(Machine::MOWER, 0.0, -22.0, 0.3, 4.0), None);
}

#[test]
fn lateral_tilt_keeps_level_braking_when_slope_is_reported() {
    // At 3.0 m/s on level dry ground (3.0 m/s2), unnamed needs 0.3 + 0.6 + 1.50 = 2.40 m.
    assert_eq!(ask(Machine::UNNAMED, 0.0, 0.0, 3.0, 2.43), None);
    assert_eq!(ask(Machine::UNNAMED, 0.0, 14.0, 3.0, 2.43), None);
}
