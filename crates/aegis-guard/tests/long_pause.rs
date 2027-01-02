//! One long pause on a machine without a silence limit must not block later moves, while
//! ordinary slow steps up to the ceiling are remembered.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

fn run(
    machine: Machine,
    speed_mps: f64,
    frames: &[(f64, f64, Option<f64>)],
) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(machine);
    frames
        .iter()
        .map(|&(t_ms, range_m, approved_ms)| {
            let mut value = json!({
                "t_ms": t_ms,
                "planned_action": {"type": "drive", "speed_mps": speed_mps},
                "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": range_m}
            });
            if let Some(issued) = approved_ms {
                value["approval"] = json!({"issued_t_ms": issued});
            }
            guard.decide(&read(&value, &machine).unwrap()).err()
        })
        .collect()
}

#[test]
fn a_long_pause_on_an_unnamed_machine_does_not_lock_later_moves() {
    let times = [0.0, 100.0, 200.0, 5200.0, 5300.0, 5400.0, 5500.0];
    let frames: Vec<_> = times.map(|t| (t, 4.0, None)).into();
    assert_eq!(run(Machine::UNNAMED, 1.0, &frames), [None; 7]);
}

#[test]
fn an_unnamed_machine_remembers_a_slow_step_after_faster_ones_return() {
    // 2.0 m/s on dry ground (3.0 m/s2) needs 0.4 + 0.667 = 1.067 m plus the margin.
    // After a 350 ms gap the margin is 0.70 m (1.767 m in all), so 1.60 m stops even 100 ms later.
    let frames = [(0.0, 3.0, None), (350.0, 2.3, None), (450.0, 1.6, None)];
    assert_eq!(
        run(Machine::UNNAMED, 2.0, &frames),
        [None, None, Some(Reason::TooClose)]
    );
}

#[test]
fn a_silence_does_not_grow_the_margin_beyond_the_silence_limit() {
    let frames = [
        (0.0, 4.0, None),
        (1000.0, 4.0, None),
        (1100.0, 1.50, Some(1050.0)),
    ];
    assert_eq!(
        run(Machine::MOWER, 1.5, &frames),
        [None, Some(Reason::Silence), None]
    );
}
