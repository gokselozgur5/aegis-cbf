//! A control loop that asks faster than the range sensor measures must still see a walker.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

#[test]
fn a_fast_control_loop_with_a_slower_range_sensor_still_sees_a_walker() {
    let mut guard = Guard::new(Machine::MOWER);
    let seen: Vec<_> = (0..=20)
        .map(|step| {
            let t_ms = f64::from(step * 25);
            let age_ms = f64::from((step % 4) * 25);
            let range_m = 1.7 - 0.2 * f64::from(step / 4);
            let value = json!({
                "t_ms": t_ms,
                "planned_action": {"type": "drive", "speed_mps": 1.0},
                "sensors": {
                    "last_update_ms": age_ms,
                    "rain_mm": 0,
                    "speed_mps": 1.0,
                    "forward_clearance_m": range_m
                }
            });
            guard.decide(&read(&value, &Machine::MOWER).unwrap()).err()
        })
        .collect();
    assert_eq!(seen[..8], [None; 8]);
    assert_eq!(seen[8], Some(Reason::TooClose));
}

#[test]
fn one_step_just_above_one_mps_counts_at_once() {
    let mut guard = Guard::new(Machine::MOWER);
    let seen = [(0.0, 1.50), (100.0, 1.30)].map(|(t_ms, range_m)| {
        let value = json!({
            "t_ms": t_ms,
            "planned_action": {"type": "drive", "speed_mps": 0.5},
            "sensors": {
                "last_update_ms": 0,
                "rain_mm": 0,
                "speed_mps": 0.5,
                "forward_clearance_m": range_m
            }
        });
        guard.decide(&read(&value, &Machine::MOWER).unwrap()).err()
    });
    assert_eq!(seen, [None, Some(Reason::TooClose)]);
}
