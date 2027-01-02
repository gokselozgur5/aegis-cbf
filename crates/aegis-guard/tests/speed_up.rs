//! Without a speed sensor, a mower that starts or speeds up is still slower than its plan.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

fn step(
    g: &mut Guard,
    t_ms: f64,
    range_m: f64,
    plan_mps: f64,
    person: bool,
    app: Option<f64>,
) -> Option<Reason> {
    let mut frame = json!({
        "t_ms": t_ms,
        "planned_action": {"type": "drive", "speed_mps": plan_mps},
        "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": range_m, "front_person": person}
    });
    if let Some(issued) = app {
        frame["approval"] = json!({"issued_t_ms": issued});
    }
    g.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
}

#[test]
fn starting_from_rest_without_a_speed_sensor_stops_in_time() {
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(step(&mut g, 0.0, 1.09, 0.95, false, None), None);
    assert_eq!(
        step(&mut g, 100.0, 0.91, 0.95, false, None),
        Some(Reason::TooClose)
    );
}

#[test]
fn restarting_without_a_speed_sensor_sees_a_walker() {
    let mut g = Guard::new(Machine::MOWER);
    let ranges = [2.80, 2.68, 2.56, 2.43, 2.28, 2.11, 1.92, 1.71, 1.48];
    let seen: Vec<_> = ranges
        .iter()
        .enumerate()
        .map(|(i, &r)| {
            step(
                &mut g,
                i as f64 * 100.0,
                r,
                1.2,
                i == 0,
                (i == 2).then_some(180.0),
            )
        })
        .collect();
    assert_eq!(seen[2], None);
    assert!(seen[3..=6].contains(&Some(Reason::TooClose)), "{seen:?}");
}

#[test]
fn stepping_up_speed_without_a_sensor_sees_a_slow_walker() {
    let mut g = Guard::new(Machine::MOWER);
    let ranges = [2.20, 2.12, 2.04, 1.95, 1.84, 1.71, 1.56, 1.39, 1.20];
    let seen: Vec<_> = ranges
        .iter()
        .enumerate()
        .map(|(i, &r)| {
            step(
                &mut g,
                1000.0 + i as f64 * 100.0,
                r,
                if i < 2 { 0.3 } else { 1.5 },
                false,
                None,
            )
        })
        .collect();
    assert!(seen[2..=5].contains(&Some(Reason::TooClose)), "{seen:?}");
}
