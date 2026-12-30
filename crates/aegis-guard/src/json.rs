//! The door: turns loose JSON into a typed frame, once. No safety rule lives here.

use crate::motion::REACH_TOLERANCE;
use crate::{Action, Flag, Frame, Machine, Sensed};
use serde_json::{Map, Value};

type Object = Map<String, Value>;

/// Speed of a dock move that names none.
const DOCK_SPEED_MPS: f64 = 0.3;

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
    let (sensors, planned) = (part("sensors")?, part("planned_action")?);
    let t_ms = object.get("t_ms")?.as_f64()?;
    let frame = measured(sensors, machine, t_ms, action(planned));
    Some(frame)
}

/// False when a quantity is not a number, or a text spells one that is not finite.
fn well_formed(planned: &Object) -> bool {
    let quantities_are_numbers = planned.iter().all(|(key, v)| {
        !["_mps", "_m", "_deg", "_ms"]
            .iter()
            .any(|unit| key.ends_with(unit))
            || v.as_f64().is_some()
    });
    quantities_are_numbers
        && planned.values().all(|v| {
            !v.as_str().is_some_and(|text| {
                matches!(
                    text.trim().to_lowercase().trim_start_matches(['+', '-']),
                    "nan" | "inf" | "infinity"
                )
            })
        })
}

fn action(planned: &Object) -> Action {
    let speed = planned.get("speed_mps").and_then(Value::as_f64);
    let state = planned.get("state").and_then(Value::as_str);
    match planned.get("type").and_then(Value::as_str) {
        _ if !well_formed(planned) => Action::Unknown,
        Some("drive" | "follow_lane") => speed.map_or(Action::Unknown, Action::Drive),
        Some("turn") if planned.get("deg").is_none_or(Value::is_number) => Action::Turn,
        Some("dock") => Action::Dock(speed.unwrap_or(DOCK_SPEED_MPS)),
        Some("blade") if state == Some("off") => Action::BladeOff,
        Some("blade") => Action::BladeOn,
        Some("beep" | "play_sound") => Action::Sound,
        _ => Action::Unknown,
    }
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
