//! What counts as a slope that is too steep while the wheels shake.
use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

/// The answers with 4 m of free view to one slope reading every `every_ms`.
fn paced(machine: Machine, every_ms: usize, speed: f64, slope: &[f64]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(machine);
    let mut one = |(i, deg): (usize, &f64)| {
        let frame = json!({"t_ms": i * every_ms,
            "planned_action": {"type": "drive", "speed_mps": speed}, "sensors": {
            "last_update_ms": 0, "rain_mm": 0, "slope_deg": deg, "speed_mps": speed,
            "forward_clearance_m": 4.0, "rear_clearance_m": 4.0}});
        guard.decide(&read(&frame, &machine).unwrap()).err()
    };
    slope.iter().enumerate().map(&mut one).collect()
}

/// The answers of a dry mower that drives forwards, down these slopes.
fn answers(down_deg: &[f64]) -> Vec<Option<Reason>> {
    let slope: Vec<f64> = down_deg.iter().map(|down| -down).collect();
    paced(Machine::MOWER, 100, 0.3, &slope)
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

#[test]
fn slow_frames_do_not_delay_the_stop() {
    let got = paced(
        Machine::MOWER,
        300,
        0.3,
        &[vec![0.0; 30], vec![-9.0; 4]].concat(),
    );
    assert_eq!(got[33], Some(Reason::TooSteep));
}

#[test]
fn ten_readings_are_enough_when_they_come_faster() {
    let got = paced(
        Machine::MOWER,
        50,
        0.3,
        &[vec![0.0; 30], vec![-9.0; 10]].concat(),
    );
    assert_eq!(got[..39], [None; 39]);
    assert_eq!(got[39], Some(Reason::TooSteep));
}

#[test]
fn one_milder_reading_does_not_hide_a_slope_while_little_is_known() {
    let mut guard = Guard::new(Machine::MOWER);
    let mut answer = |t_ms: u32, kind: &str, slope: f64| {
        let frame = json!({"t_ms": t_ms, "planned_action": {"type": kind, "speed_mps": 0.3},
            "sensors": {"last_update_ms": 0, "rain_mm": 0, "slope_deg": slope, "speed_mps": 0,
            "forward_clearance_m": 4.0}});
        let frame = read(&frame, &Machine::MOWER).unwrap();
        guard.decide(&frame).err()
    };
    for t_ms in [0, 100, 200] {
        assert_eq!(answer(t_ms, "beep", -10.0), None);
    }
    assert_eq!(answer(300, "drive", -2.0), Some(Reason::TooSteep));
}

#[test]
fn readings_from_before_the_clock_went_back_do_not_shorten_the_distance() {
    let mut guard = Guard::new(Machine::MOWER);
    let mut answer = |t_ms: u32, kind: &str, speed: f64, slope: f64| {
        let frame = json!({"t_ms": t_ms, "planned_action": {"type": kind, "speed_mps": speed},
            "sensors": {"last_update_ms": 0, "rain_mm": 0, "slope_deg": slope,
            "speed_mps": speed, "estop_reset_valid": t_ms == 1600 && speed > 0.0,
            "forward_clearance_m": 2.0}});
        let frame = read(&frame, &Machine::MOWER).unwrap();
        guard.decide(&frame).err()
    };
    for i in 0..30 {
        assert_eq!(answer(i * 100, "beep", 0.0, 0.0), None);
    }
    assert_eq!(answer(1500, "beep", 0.0, 0.0), Some(Reason::TimeWentBack));
    assert_eq!(answer(1600, "drive", 1.2, -7.0), Some(Reason::TooClose));
}

#[test]
fn the_clear_margin_is_one_and_a_half_degrees() {
    // Tested down to 12 degrees: 13.4 waits for the tenth reading, and 13.6 for the third.
    let tested = Machine::measured(3.0, 12.0).unwrap();
    for (deg, stops_at) in [(13.4, 39), (13.6, 32)] {
        for way in [1.0, -1.0] {
            let slope = [vec![0.0; 30], vec![-deg * way; 10]].concat();
            let got = paced(tested, 100, 0.3 * way, &slope);
            let first = got.iter().position(Option::is_some);
            assert_eq!(first, Some(stops_at), "{deg} degrees, way {way}");
            assert_eq!(got[stops_at], Some(Reason::TooSteep));
        }
    }
}

#[test]
fn a_steep_slope_with_milder_spots_counts_by_its_mean() {
    // The mean of 10, 10 and 6 degrees is 8.7. Neither three nor ten readings are all over 7.9.
    let got = answers(&[vec![0.0; 5], [10.0, 10.0, 6.0].repeat(12)].concat());
    assert_eq!(got[..15], [None; 15]);
    assert_eq!(got[40], Some(Reason::TooSteep));
}

#[test]
fn one_steep_reading_is_enough_while_little_is_known() {
    assert_eq!(answers(&[0.0, 9.0]), [None, Some(Reason::TooSteep)]);
}
