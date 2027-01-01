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

/// Frames every 25 ms that carry one sample for 100 ms. From 100 ms on the range stays the same.
fn fast_loop(range_m: f64, frames: u32) -> Vec<(f64, f64, f64)> {
    let first = |i: u32| if i < 4 { range_m + 0.15 } else { range_m };
    (0..frames)
        .map(|i| (25.0 * f64::from(i), 25.0 * f64::from(i % 4), first(i)))
        .collect()
}

#[test]
fn a_loop_faster_than_the_sensor_counts_the_way_between_two_samples() {
    // The same wall as above. Between two samples lie 0.15 m, not the 0.0375 m of one frame.
    let seen = answers(1.5, &fast_loop(1.55, 9));
    assert_eq!(seen[7..], [None, Some(Reason::TooClose)]);
}

#[test]
fn a_loop_faster_than_the_sensor_finds_a_range_that_stays_frozen() {
    // 350 ms after the range froze at 2 m the mower has driven 0.525 m towards it.
    let seen = answers(1.5, &fast_loop(2.0, 19));
    assert_eq!(seen[17..], [None, Some(Reason::FrozenRange)]);
}
