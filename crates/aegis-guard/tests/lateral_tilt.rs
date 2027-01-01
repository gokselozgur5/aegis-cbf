//! A large tilt takes wheel grip away even when the longitudinal slope is mild or level.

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
fn a_large_lateral_tilt_is_too_steep_even_with_a_level_or_mild_slope() {
    assert_eq!(
        ask(Machine::MOWER, 0.0, 24.0, 1.5, 4.0),
        Some(Reason::TooSteep)
    );
    assert_eq!(
        ask(Machine::MOWER, -3.0, 20.0, 0.3, 4.0),
        Some(Reason::TooSteep)
    );
    assert_eq!(
        ask(Machine::MOWER, 0.0, -22.0, 0.3, 4.0),
        Some(Reason::TooSteep)
    );
}

#[test]
fn a_moderate_lateral_tilt_lengthens_the_level_braking_distance() {
    // At 3.0 m/s on level dry ground (3.0 m/s2), unnamed needs 0.3 + 0.6 + 1.50 = 2.40 m.
    // A 14 deg lean reduces normal grip to 2.91 m/s2 and needs 2.446 m, so 2.43 m stops.
    assert_eq!(ask(Machine::UNNAMED, 0.0, 0.0, 3.0, 2.43), None);
    assert_eq!(
        ask(Machine::UNNAMED, 0.0, 14.0, 3.0, 2.43),
        Some(Reason::TooClose)
    );
}
