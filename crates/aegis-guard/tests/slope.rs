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
    // The braking still counts below the tested slope.
    let weak = Machine::measured(1.2, 12.0).unwrap();
    assert_eq!(drive(weak, -5.0, 0.0), None);
    assert_eq!(drive(weak, -6.0, 0.0), STEEP);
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
    ] {
        assert_eq!(
            Machine::measured(brake, steepest),
            None,
            "{brake} {steepest}"
        );
    }
}
