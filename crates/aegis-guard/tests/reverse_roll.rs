//! Reversing does not hide an obstacle ahead while the mower still rolls forwards.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

fn decide(plan_mps: f64, speed_mps: f64, ahead_m: f64, behind_m: f64) -> Option<Reason> {
    let frame = json!({
        "t_ms": 0.0,
        "planned_action": {"type": "drive", "speed_mps": plan_mps},
        "sensors": {
            "last_update_ms": 0,
            "rain_mm": 0,
            "speed_mps": speed_mps,
            "forward_clearance_m": ahead_m,
            "rear_clearance_m": behind_m
        }
    });
    let typed = read(&frame, &Machine::MOWER).unwrap();
    Guard::new(Machine::MOWER).decide(&typed).err()
}

#[test]
fn a_plan_to_reverse_checks_the_wall_ahead_while_rolling_forwards() {
    // At 1.2 m/s on dry level ground, stopping needs max(0.3, 1.2 * 0.3) + 1.2 * 0.2
    // + 1.2^2 / (2 * 1.67) = 0.36 + 0.24 + 0.4311 = 1.0311 m ahead.
    assert_eq!(decide(0.3, 1.2, 0.35, 4.0), Some(Reason::TooClose));
    assert_eq!(decide(-0.3, 1.2, 0.35, 4.0), Some(Reason::TooClose));
    assert_eq!(decide(-0.3, 1.2, 1.03, 4.0), Some(Reason::TooClose));
    assert_eq!(decide(-0.3, 1.2, 1.04, 4.0), None);
    // Standing or rolling backwards near the wall ahead can still back out.
    assert_eq!(decide(-0.3, 0.0, 0.35, 4.0), None);
    assert_eq!(decide(-0.3, -0.3, 0.35, 4.0), None);
}
