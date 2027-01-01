//! Tightening speed estimates and sample times must never let a frame through that main refused.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

#[test]
fn stepping_down_planned_speed_does_not_subtract_old_speed_two_frames_later() {
    let mut g = Guard::new(Machine::MOWER);
    let frames = [
        (0.0, 1.60, 1.03),
        (150.0, 1.445, 1.03),
        (300.0, 1.29, 0.01),
        (450.0, 1.135, 0.01),
    ];
    let seen: Vec<_> = frames
        .map(|(t_ms, range_m, plan)| {
            let v = json!({
                "t_ms": t_ms,
                "planned_action": {"type": "drive", "speed_mps": plan},
                "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": range_m}
            });
            g.decide(&read(&v, &Machine::MOWER).unwrap()).err()
        })
        .into();
    assert_eq!(seen[3], Some(Reason::TooClose));
}

#[test]
fn an_aged_repeat_at_startup_still_pairs_with_the_next_fresh_sample() {
    let mut g = Guard::new(Machine::MOWER);
    let frames = [
        (0.0, 0.0, 1.108, 0.0),
        (100.0, 100.0, 1.108, 0.2),
        (200.0, 100.0, 0.986, 0.4),
    ];
    let seen: Vec<_> = frames
        .map(|(t_ms, age_ms, range_m, speed)| {
            let v = json!({
                "t_ms": t_ms,
                "planned_action": {"type": "drive", "speed_mps": 0.877},
                "sensors": {"last_update_ms": age_ms, "rain_mm": 0, "speed_mps": speed, "forward_clearance_m": range_m}
            });
            g.decide(&read(&v, &Machine::MOWER).unwrap()).err()
        })
        .into();
    assert_eq!(seen, [None, None, Some(Reason::TooClose)]);
}
