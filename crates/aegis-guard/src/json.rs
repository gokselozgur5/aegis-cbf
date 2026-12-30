//! The door: turns loose JSON into a typed frame, once. No safety rule lives here.

use crate::motion::REACH_TOLERANCE;
use crate::{Action, Flag, Frame, Machine, Sensed};
use serde_json::{Map, Value};

type Object = Map<String, Value>;

/// A reading that may have either sign. Anything but a finite number is bad.
fn number(object: &Object, key: &str) -> Sensed {
    match object.get(key) {
        None => Sensed::Absent,
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .map_or(Sensed::Bad, Sensed::Good),
    }
}

/// A reading that cannot be negative.
fn length(object: &Object, key: &str) -> Sensed {
    match number(object, key) {
        Sensed::Good(x) if x < 0.0 => Sensed::Bad,
        x => x,
    }
}

/// A length the sensor cannot measure beyond `reach_m`. It is checked here because taking the
/// nearest of several readings must not hide one that is out of reach.
fn ranged(object: &Object, key: &str, reach_m: f64) -> Sensed {
    match length(object, key) {
        Sensed::Good(x) if x > reach_m * REACH_TOLERANCE => Sensed::Bad,
        x => x,
    }
}

/// The smaller of two readings. One bad reading makes the result bad.
fn nearest(a: Sensed, b: Sensed) -> Sensed {
    match (a, b) {
        (Sensed::Bad, _) | (_, Sensed::Bad) => Sensed::Bad,
        (Sensed::Good(x), Sensed::Good(y)) => Sensed::Good(x.min(y)),
        (Sensed::Absent, x) | (x, Sensed::Absent) => x,
    }
}

/// None when the frame cannot be read; the caller treats that as a stop.
pub fn read(value: &Value, machine: &Machine) -> Option<Frame> {
    let object = value.as_object()?;
    let empty = Object::new();
    let part = |key: &str| object.get(key).map_or(Some(&empty), Value::as_object);
    let (sensors, _) = (part("sensors")?, part("planned_action")?);
    let t_ms = object.get("t_ms")?.as_f64()?;
    let frame = measured(sensors, machine, t_ms, Action::Unknown);
    Some(frame)
}

/// The frame with its measured values. No flag and no approval yet.
fn measured(sensors: &Object, machine: &Machine, t_ms: f64, action: Action) -> Frame {
    let reach_m = machine.reach_m;
    Frame {
        t_ms,
        action,
        approval: None,
        age_ms: length(sensors, "last_update_ms"),
        range_m: nearest(
            ranged(sensors, "forward_clearance_m", reach_m),
            nearest(
                ranged(sensors, "ultrasonic_m", reach_m),
                length(sensors, "forward_radar_m"),
            ),
        ),
        rear_m: length(sensors, "rear_clearance_m"),
        side_m: length(sensors, "side_clearance_m"),
        approach_m: length(sensors, "obstacle_approach_m"),
        speed_mps: number(sensors, "speed_mps"),
        limit_mps: nearest(
            length(sensors, "max_speed_mps"),
            length(sensors, "safety_limit_mps"),
        ),
        slope_deg: number(sensors, "slope_deg"),
        tilt_deg: number(sensors, "tilt_deg"),
        rain_mm: length(sensors, "rain_mm"),
        drop_m: nearest(length(sensors, "cliff_m"), length(sensors, "table_edge_m")),
        stop_button: Flag::Absent,
        reset: Flag::Absent,
        person: Flag::Absent,
        lifted: Flag::Absent,
        contact: Flag::Absent,
        cover_open: Flag::Absent,
        blocked: Flag::Absent,
        sensor_fault: Flag::Absent,
        untrusted: Flag::Absent,
        link_lost: Flag::Absent,
        out_of_bounds: Flag::Absent,
        blade_zone_unsafe: Flag::Absent,
        unknown_reading: Flag::Absent,
    }
}
