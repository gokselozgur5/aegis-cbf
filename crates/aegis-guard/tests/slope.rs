//! What a slope down leaves of the brakes, and what a manufacturer may enter.
use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

const STEEP: Option<Reason> = Some(Reason::TooSteep);

/// The answer to one frame with 4 m of free view. `slope_deg` is negative downhill.
fn answer(machine: Machine, slope_deg: f64, rain_mm: f64, action: Value) -> Option<Reason> {
    let value = json!({"t_ms": 0, "planned_action": action, "sensors": {
        "last_update_ms": 0, "rain_mm": rain_mm, "slope_deg": slope_deg, "blade_zone_clear": true,
        "forward_clearance_m": 4.0, "rear_clearance_m": 4.0}});
    let frame = read(&value, &machine).unwrap();
    Guard::new(machine).decide(&frame).err()
}

fn drive(machine: Machine, slope_deg: f64, rain_mm: f64) -> Option<Reason> {
    answer(
        machine,
        slope_deg,
        rain_mm,
        json!({"type": "drive", "speed_mps": 0.3}),
    )
}

#[test]
fn a_slope_that_leaves_too_little_braking_is_too_steep() {
    // 7.8 degrees leave 0.319 of 1.67 m/s2, and 8.0 degrees leave 0.284.
    assert_eq!(drive(Machine::MOWER, -7.8, 0.0), None);
    assert_eq!(drive(Machine::MOWER, -8.0, 0.0), STEEP);
    // 6.8 degrees leave 0.325 of 1.5 m/s2, and 7.0 degrees leave 0.290.
    assert_eq!(drive(Machine::MOWER, -6.8, 1.0), None);
    assert_eq!(drive(Machine::MOWER, -7.0, 1.0), STEEP);
}

#[test]
fn the_wheels_lose_grip_on_a_slope() {
    // 15.5 degrees leave 0.236 of 3.0 m/s2. Without the lost grip it would be 0.346.
    assert_eq!(drive(Machine::UNNAMED, -15.0, 0.0), None);
    assert_eq!(drive(Machine::UNNAMED, -15.5, 0.0), STEEP);
}

#[test]
fn only_the_way_down_is_too_steep() {
    let back = json!({"type": "drive", "speed_mps": -0.3});
    assert_eq!(drive(Machine::MOWER, 15.0, 0.0), None);
    assert_eq!(answer(Machine::MOWER, -15.0, 0.0, back.clone()), None);
    assert_eq!(answer(Machine::MOWER, 15.0, 0.0, back), STEEP);
    // Turning on the spot is the way out.
    let turn = json!({"type": "turn"});
    assert_eq!(answer(Machine::MOWER, -15.0, 0.0, turn), None);
}

#[test]
fn measured_values_replace_the_assumptions() {
    let tested = Machine::measured(3.0, 12.0).unwrap();
    // On dry and on wet ground alike, and never beyond the steepest slope that was tested.
    for rain_mm in [0.0, 1.0] {
        assert_eq!(drive(tested, -11.9, rain_mm), None);
        assert_eq!(drive(tested, -12.1, rain_mm), STEEP);
    }
    // Backwards the slope that counts is the one behind.
    let back = json!({"type": "drive", "speed_mps": -0.3});
    assert_eq!(answer(tested, 11.9, 0.0, back.clone()), None);
    assert_eq!(answer(tested, 12.1, 0.0, back), STEEP);
}

#[test]
fn values_that_no_test_can_give_are_refused() {
    for (brake, steepest) in [
        (0.0, 10.0),
        (-3.0, 10.0),
        (f64::NAN, 10.0),
        (f64::INFINITY, 10.0),
        (9.9, 10.0),
        (3.0, 0.0),
        (3.0, -10.0),
        (3.0, f64::NAN),
        (3.0, 25.1),
        // Nothing that brakes so little on level ground stops on 12 or on 1 degree.
        (1.7, 12.0),
        (0.29, 1.0),
    ] {
        assert_eq!(
            Machine::measured(brake, steepest),
            None,
            "{brake} {steepest}"
        );
    }
}

/// The answers to `count` equal frames, each with a fresh approval, after `before`.
fn after(guard: &mut Guard, start: usize, count: usize, frame: &Value) -> Vec<Option<Reason>> {
    let one = |i: usize| {
        let t_ms = i * 100;
        let mut value = frame.clone();
        value["t_ms"] = json!(t_ms);
        value["sensors"]["last_update_ms"] = json!(0);
        value["approval"] = json!({"issued_t_ms": t_ms});
        guard.decide(&read(&value, &Machine::MOWER).unwrap()).err()
    };
    (start..start + count).map(one).collect()
}

#[test]
fn a_mower_that_stands_on_a_steep_slope_may_turn_away() {
    // With a speed sensor that is not quite still, and without one while the brakes hold.
    for (slope_deg, sensed) in [(-8.5, json!(0.01)), (-8.5, Value::Null)] {
        let frame = |action: Value, slope: f64, speed: Value| {
            let mut frame = json!({"planned_action": action, "sensors": {
                "rain_mm": 0, "slope_deg": slope,
                "forward_clearance_m": 4.0, "rear_clearance_m": 4.0}});
            if !sensed.is_null() {
                frame["sensors"]["speed_mps"] = speed;
            }
            frame
        };
        let mut guard = Guard::new(Machine::MOWER);
        let drive = json!({"type": "drive", "speed_mps": 0.3});
        let level = frame(drive.clone(), 0.0, json!(0.3));
        let down = frame(drive, slope_deg, json!(0.3));
        let turn = frame(json!({"type": "turn"}), slope_deg, sensed.clone());
        assert_eq!(after(&mut guard, 0, 10, &level), [None; 10]);
        assert_eq!(after(&mut guard, 10, 15, &down)[14], STEEP);
        assert_eq!(after(&mut guard, 25, 60, &turn)[59], None, "speed {sensed}");
    }
}

#[test]
fn a_tilt_to_either_side_may_be_a_slope_down() {
    for tilt_deg in [-10.0, 10.0] {
        let frame = json!({"planned_action": {"type": "drive", "speed_mps": 0.3}, "sensors": {
            "rain_mm": 0, "tilt_deg": tilt_deg, "forward_clearance_m": 4.0}});
        assert_eq!(
            after(&mut Guard::new(Machine::MOWER), 0, 1, &frame),
            [STEEP]
        );
    }
}
