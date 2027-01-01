//! A range reading that freezes near a wall leaves less room with every step driven blind.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

fn answers(speed_mps: f64, steps: &[(f64, f64, f64)]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let key = if speed_mps < 0.0 {
        "rear_clearance_m"
    } else {
        "forward_clearance_m"
    };
    steps
        .iter()
        .map(|&(t_ms, age_ms, range_m)| {
            let value = json!({
                "t_ms": t_ms,
                "planned_action": {"type": "drive", "speed_mps": speed_mps},
                "sensors": {
                    "last_update_ms": age_ms,
                    "rain_mm": 0,
                    "speed_mps": speed_mps,
                    "forward_clearance_m": 4.0,
                    "rear_clearance_m": 4.0,
                    key: range_m
                }
            });
            guard.decide(&read(&value, &Machine::MOWER).unwrap()).err()
        })
        .collect()
}

#[test]
fn a_range_that_freezes_near_a_wall_stops_while_room_to_brake_remains() {
    // At 1.5 m/s the mower needs 1.424 m. When 1.50 m repeats 100 ms later, at most 1.35 m remain.
    let frozen = [(0.0, 0.0, 1.65), (100.0, 0.0, 1.50), (200.0, 0.0, 1.50)];
    assert_eq!(answers(1.5, &frozen), [None, None, Some(Reason::TooClose)]);
    assert_eq!(answers(-1.5, &frozen), [None, None, Some(Reason::TooClose)]);
}

#[test]
fn a_repeated_sample_whose_age_grows_is_not_counted_twice_as_frozen() {
    let aged = [(0.0, 0.0, 1.50), (25.0, 25.0, 1.50)];
    assert_eq!(answers(1.5, &aged), [None, None]);
}
