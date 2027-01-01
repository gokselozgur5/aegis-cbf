//! A turning blade stops for something right next to the mower, or approaching from behind.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

fn run(frames: &[(f64, Value, Value)]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    frames
        .iter()
        .map(|(t_ms, action, extra)| {
            let mut sensors =
                json!({"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": 4.0});
            for (k, v) in extra.as_object().unwrap() {
                sensors[k] = v.clone();
            }
            let frame = json!({"t_ms": t_ms, "planned_action": action, "sensors": sensors});
            guard.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
        })
        .collect()
}

#[test]
fn a_range_inside_the_turn_margin_refuses_a_turning_blade() {
    let beep = json!({"type": "beep"});
    let blade = json!({"type": "blade", "state": "on"});
    for key in ["forward_clearance_m", "rear_clearance_m"] {
        let frames = [
            (0.0, beep.clone(), json!({key: 0.05})),
            (
                100.0,
                blade.clone(),
                json!({key: 0.05, "blade_zone_clear": true}),
            ),
        ];
        assert_eq!(run(&frames), [None, Some(Reason::TooClose)], "{key}");
        let fence = [(
            0.0,
            blade.clone(),
            json!({key: 0.15, "blade_zone_clear": true}),
        )];
        assert_eq!(run(&fence), [None], "{key} fence");
    }
}

#[test]
fn somebody_who_comes_up_behind_a_forward_mowing_mower_stops_it() {
    let start = json!({"blade_zone_clear": true, "rear_clearance_m": 1.0, "speed_mps": 0.0});
    let mut frames = vec![(0.0, json!({"type": "blade", "state": "on"}), start)];
    for step in 1..=9 {
        let rear_m = 1.0 - 0.1 * f64::from(step);
        let s = json!({"blade_zone_clear": true, "rear_clearance_m": rear_m, "speed_mps": 0.5});
        frames.push((
            f64::from(step * 100),
            json!({"type": "drive", "speed_mps": 0.5}),
            s,
        ));
    }
    let seen = run(&frames);
    assert!(seen[1..=6].contains(&Some(Reason::TooClose)), "{seen:?}");
}
