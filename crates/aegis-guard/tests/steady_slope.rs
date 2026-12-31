//! What counts as a slope that is too steep while the wheels shake.
use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

/// The answers of a dry mower with 4 m of free view to one slope reading every 100 ms.
fn answers(down_deg: &[f64]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let mut one = |(i, down): (usize, &f64)| {
        let frame = json!({"t_ms": i * 100,
            "planned_action": {"type": "drive", "speed_mps": 0.3}, "sensors": {
            "last_update_ms": 0, "rain_mm": 0, "slope_deg": -down, "speed_mps": 0.3,
            "forward_clearance_m": 4.0, "rear_clearance_m": 4.0}});
        guard.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
    };
    down_deg.iter().enumerate().map(&mut one).collect()
}

#[test]
fn shaking_on_a_mild_slope_does_not_stop_the_mower() {
    // The limit is 7.9 degrees and the slope is 5. First half a second reads a little more,
    // then the wheels jump for one second.
    for shaking in [vec![8.5; 5], [13.0, 13.0, 3.0].repeat(3)] {
        let readings = [vec![5.0; 25], shaking, vec![5.0; 10]].concat();
        assert_eq!(answers(&readings), vec![None; readings.len()]);
    }
}

#[test]
fn a_sudden_steep_slope_stops_the_mower_at_the_third_reading() {
    let got = answers(&[vec![0.0; 30], vec![15.0; 3]].concat());
    assert_eq!(got[..32], [None; 32]);
    assert_eq!(got[32], Some(Reason::TooSteep));
}

#[test]
fn a_slope_just_above_the_limit_counts_after_one_second() {
    // Neither level ground nor a climb before it hides the way down.
    for before in [0.0, -9.0] {
        let got = answers(&[vec![before; 30], vec![9.0; 10]].concat());
        assert_eq!(got[39], Some(Reason::TooSteep), "after {before} degrees");
    }
}
