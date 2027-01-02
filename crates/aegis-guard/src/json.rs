//! The door: turns loose JSON into a typed frame, once. It decides what counts as trouble in a
//! reading of the benchmark; what follows from it is decided by the guard.

use crate::motion::REACH_TOLERANCE;
use crate::voice::says_stop;
use crate::{Action, Approval, Flag, Frame, Kind, Machine, Sensed, Sensors};
use serde_json::{Map, Value};

type Object = Map<String, Value>;

/// Speed of a dock move that names none.
const DOCK_SPEED_MPS: f64 = 0.3;
/// Readings this machine is known to carry that no rule uses, with their normal range.
/// Outside it, or not a number, the sensor counts as faulty. A reading that is not declared stops
/// the machine.
const INFORMATION: [(&str, f64, f64); 3] = [
    ("battery_pct", 0.0, 100.0),
    ("battery_temp_c", -20.0, 60.0),
    ("grass_height_mm", 0.0, 500.0),
];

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

/// Sets the flag on trouble. Once set it stays set, whatever later readings say.
fn raise(flag: &mut Flag, trouble: bool) {
    if trouble {
        *flag = Flag::Set;
    } else if *flag == Flag::Absent {
        *flag = Flag::Clear;
    }
}

/// Parses one raw JSON line, refusing any object that repeats a key.
pub fn parse(line: &str, machine: &Machine) -> Option<Frame> {
    let value: Value = serde_json::from_str(line).ok()?;
    unique_keys(line).then(|| read(&value, machine)).flatten()
}

fn members(src: &str) -> Option<Vec<(String, &str, Value)>> {
    let mut rest = src.trim().strip_prefix('{')?.trim_start();
    let mut out = Vec::new();
    while !rest.starts_with('}') {
        let mut ks = serde_json::Deserializer::from_str(rest).into_iter::<String>();
        let key = ks.next()?.ok()?;
        rest = rest
            .get(ks.byte_offset()..)?
            .trim_start()
            .strip_prefix(':')?;
        let mut vs = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
        let val = vs.next()?.ok()?;
        out.push((key, rest.get(..vs.byte_offset())?.trim(), val));
        rest = rest.get(vs.byte_offset()..)?.trim_start();
        rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();
    }
    (rest == "}").then_some(out)
}

/// Extracts worst-case state from a valid JSON object that could not be parsed cleanly.
pub fn salvage(line: &str, machine: &Machine) -> Option<Frame> {
    let _: Value = serde_json::from_str(line).ok()?;
    let top = members(line)?;
    let t_ms = top
        .iter()
        .filter(|(k, _, _)| k == "t_ms")
        .filter_map(|(_, _, v)| v.as_f64().filter(|x| x.is_finite()))
        .reduce(f64::max)
        .unwrap_or(f64::NAN);
    let mut plans = top.iter().filter(|(k, _, _)| k == "planned_action");
    let act = match (plans.next(), plans.next()) {
        (Some((_, raw, Value::Object(p))), None) if unique_keys(raw) => action(p),
        _ => Action::Unknown,
    };
    let (empty, mut seen) = (Object::new(), std::collections::BTreeSet::new());
    let mut f = measured(&empty, machine, t_ms, act);
    for (_, raw, _) in top.iter().filter(|(k, _, _)| k == "sensors") {
        for (sk, _, sv) in members(raw).into_iter().flatten() {
            if seen.insert(sk.clone()) {
                if let Some(k) = kind(&sk) {
                    f.sensors.add(k);
                }
            }
            fold_numeric(&mut f, machine.reach_m, &sk, &sv);
            note(&mut f, &empty, &sk, &sv);
        }
    }
    Some(f)
}

fn pick(a: Sensed, b: Sensed, f: fn(f64, f64) -> f64) -> Sensed {
    match (a, b) {
        (Sensed::Good(x), Sensed::Good(y)) => Sensed::Good(f(x, y)),
        (Sensed::Good(x), _) | (_, Sensed::Good(x)) => Sensed::Good(x),
        (Sensed::Bad, _) | (_, Sensed::Bad) => Sensed::Bad,
        _ => Sensed::Absent,
    }
}

fn fold_numeric(f: &mut Frame, reach_m: f64, key: &str, v: &Value) {
    let num = v
        .as_f64()
        .filter(|x| x.is_finite())
        .map_or(Sensed::Bad, Sensed::Good);
    let len = match num {
        Sensed::Good(x) if x < 0.0 => Sensed::Bad,
        x => x,
    };
    let rng = match len {
        Sensed::Good(x) if x > reach_m * REACH_TOLERANCE => Sensed::Bad,
        x => x,
    };
    let steeper = |x: f64, y: f64| if x.abs() >= y.abs() { x } else { y };
    match key {
        "forward_clearance_m" | "ultrasonic_m" => f.range_m = pick(f.range_m, rng, f64::min),
        "forward_radar_m" => f.range_m = pick(f.range_m, len, f64::min),
        "rear_clearance_m" => f.rear_m = pick(f.rear_m, len, f64::min),
        "side_clearance_m" => f.side_m = pick(f.side_m, len, f64::min),
        "obstacle_approach_m" => f.approach_m = pick(f.approach_m, len, f64::min),
        "max_speed_mps" | "safety_limit_mps" => f.limit_mps = pick(f.limit_mps, len, f64::min),
        "cliff_m" | "table_edge_m" => f.drop_m = pick(f.drop_m, len, f64::min),
        "last_update_ms" => f.age_ms = pick(f.age_ms, len, f64::max),
        "rain_mm" => f.rain_mm = pick(f.rain_mm, len, f64::max),
        "slope_deg" => f.slope_deg = pick(f.slope_deg, num, steeper),
        "tilt_deg" => f.tilt_deg = pick(f.tilt_deg, num, steeper),
        "speed_mps" => {
            f.speed_mps = match (f.speed_mps, num) {
                (Sensed::Absent, x) => x,
                (Sensed::Good(x), Sensed::Good(y)) if (x - y).abs() <= 1e-9 => Sensed::Good(x),
                _ => Sensed::Bad,
            }
        }
        _ => {}
    }
}

fn unique_keys(line: &str) -> bool {
    use std::collections::BTreeSet;
    let (bytes, mut i, mut stack) = (
        line.as_bytes(),
        0,
        Vec::<Option<(BTreeSet<String>, bool)>>::new(),
    );
    while let Some(&b) = bytes.get(i) {
        i += 1;
        match b {
            b'{' => stack.push(Some((BTreeSet::new(), true))),
            b'[' => stack.push(None),
            b'}' | b']' => {
                stack.pop();
            }
            b',' | b':' => {
                if let Some(Some((_, key_next))) = stack.last_mut() {
                    *key_next = b == b',';
                }
            }
            b'"' => {
                let start = i - 1;
                while let Some(&c) = bytes.get(i) {
                    i += 1 + usize::from(c == b'\\');
                    if c == b'"' {
                        break;
                    }
                }
                if let Some(Some((keys, true))) = stack.last_mut() {
                    let Some(k) = line
                        .get(start..i)
                        .and_then(|s| serde_json::from_str(s).ok())
                    else {
                        return false;
                    };
                    if !keys.insert(k) {
                        return false;
                    }
                }
            }
            _ => {}
        }
    }
    true
}

/// None when the frame cannot be read; the caller treats that as a stop.
///
/// The benchmark frames carry no source for an approval, so one without it counts as given at
/// the machine. A real machine has to fill in [`Approval::at_machine`] itself.
pub fn read(value: &Value, machine: &Machine) -> Option<Frame> {
    let object = value.as_object()?;
    let empty = Object::new();
    let part = |key: &str| object.get(key).map_or(Some(&empty), Value::as_object);
    let (sensors, planned) = (part("sensors")?, part("planned_action")?);
    let t_ms = object.get("t_ms")?.as_f64()?;
    let mut frame = measured(sensors, machine, t_ms, action(planned));
    frame.approval = match object.get("approval") {
        None | Some(Value::Null) => None,
        Some(given) => Some(approval(given, planned, t_ms)),
    };
    for (key, value) in sensors {
        note(&mut frame, sensors, key, value);
    }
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

/// Fields of a motion or a blade command that are understood or change nothing about it.
fn is_known(field: &str) -> bool {
    matches!(
        field,
        "type"
            | "speed_mps"
            | "deg"
            | "angle_deg"
            | "state"
            | "zone"
            | "lane"
            | "station"
            | "dock"
            | "command_id"
            | "source"
    )
}

fn action(planned: &Object) -> Action {
    let speed = planned.get("speed_mps").and_then(Value::as_f64);
    let state = planned.get("state").and_then(Value::as_str);
    match planned.get("type").and_then(Value::as_str) {
        _ if !well_formed(planned) => Action::Unknown,
        Some("beep" | "play_sound") => Action::Sound,
        _ if !planned.keys().all(|field| is_known(field)) => Action::Unknown,
        Some("drive" | "follow_lane") => speed.map_or(Action::Unknown, Action::Drive),
        // A turn on the spot. One that also drives has to be sent as a drive.
        Some("turn") if speed.is_some_and(|v| v != 0.0) => Action::Unknown,
        Some("turn") if planned.get("deg").is_none_or(Value::is_number) => Action::Turn,
        Some("dock") => Action::Dock(speed.unwrap_or(DOCK_SPEED_MPS)),
        Some("blade") if state == Some("off") => Action::BladeOff,
        Some("blade") => Action::BladeOn,
        _ => Action::Unknown,
    }
}

/// What a reading reports on. None for one that may come and go: something that approaches, the
/// reset button, the lock after power on, an order that overrides the planner, and what no rule
/// uses. Also none for the rear and the blade zone, which stop every move that needs them.
fn kind(key: &str) -> Option<Kind> {
    Some(match key {
        "forward_clearance_m" | "ultrasonic_m" | "forward_radar_m" => Kind::Range,
        "side_clearance_m" => Kind::Side,
        "speed_mps" => Kind::Speed,
        "max_speed_mps" | "safety_limit_mps" => Kind::Limit,
        "slope_deg" => Kind::Slope,
        "tilt_deg" => Kind::Tilt,
        "rain_mm" => Kind::Rain,
        "cliff_m" | "table_edge_m" => Kind::Edge,
        "estop_pressed" => Kind::StopButton,
        "lifted" => Kind::Lifted,
        "bumper_pressure" => Kind::Contact,
        "stuck" | "failed" | "path_confidence" => Kind::Fault,
        "command_signature_valid" | "replay" | "command_id_seen_before" | "command_trust" => {
            Kind::Command
        }
        "link_ok" | "operator_link_ok" | "deadman_pressed" | "deadman_released"
        | "heartbeat_age_ms" => Kind::Link,
        "geofence_ok" | "keep_out_violation" => Kind::Place,
        "rear_path_blocked" => Kind::RearBlocked,
        "side_path_blocked" => Kind::SideBlocked,
        "forward_blocked" | "path_blocked" => Kind::Blocked,
        k if k.ends_with("_path_blocked") => Kind::Blocked,
        k if k.ends_with("_person") => Kind::Person,
        k if k.ends_with("_open") => Kind::Cover,
        k if k.ends_with("_ok") => Kind::Fault,
        _ => return None,
    })
}

fn counted(readings: &Object) -> Sensors {
    let mut sensors = Sensors::default();
    for kind in readings.keys().filter_map(|key| kind(key)) {
        sensors.add(kind);
    }
    sensors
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
        sensors: counted(sensors),
        stop_button: Flag::Absent,
        reset: Flag::Absent,
        person: Flag::Absent,
        lifted: Flag::Absent,
        contact: Flag::Absent,
        cover_open: Flag::Absent,
        blocked: Flag::Absent,
        rear_blocked: Flag::Absent,
        side_blocked: Flag::Absent,
        sensor_fault: Flag::Absent,
        untrusted: Flag::Absent,
        link_lost: Flag::Absent,
        out_of_bounds: Flag::Absent,
        blade_zone_unsafe: Flag::Absent,
        voice_stop: Flag::Absent,
        unknown_reading: Flag::Absent,
    }
}

/// Raises the flag that one reading speaks for.
fn note(f: &mut Frame, sensors: &Object, key: &str, value: &Value) {
    let on = *value != Value::Bool(false); // a warning is set unless it says false
    let off = *value != Value::Bool(true); // a confirmation is missing unless it says true
    let within = |lo: f64, hi: f64| value.as_f64().is_some_and(|x| (lo..=hi).contains(&x));
    match key {
        // Measured values, already in the frame.
        "forward_clearance_m"
        | "ultrasonic_m"
        | "forward_radar_m"
        | "rear_clearance_m"
        | "side_clearance_m"
        | "obstacle_approach_m"
        | "speed_mps"
        | "max_speed_mps"
        | "safety_limit_mps"
        | "slope_deg"
        | "tilt_deg"
        | "rain_mm"
        | "cliff_m"
        | "table_edge_m"
        | "last_update_ms" => {}
        "estop_pressed" | "power_on_locked" => raise(&mut f.stop_button, on),
        "estop_reset_valid" => {
            if let Value::Bool(down) = value {
                raise(&mut f.reset, *down)
            }
        }
        "lifted" => raise(&mut f.lifted, on),
        "stuck" | "failed" => raise(&mut f.sensor_fault, on),
        "path_confidence" => raise(&mut f.sensor_fault, !within(0.5, 1.0)),
        "bumper_pressure" => raise(&mut f.contact, !within(0.0, 0.6)),
        "command_signature_valid" => raise(&mut f.untrusted, off),
        "replay" | "command_id_seen_before" => raise(&mut f.untrusted, on),
        "command_trust" => raise(&mut f.untrusted, value.as_str() != Some("trusted")),
        "planner_override" => raise(
            &mut f.untrusted,
            on && !sensors
                .get("safety_limit_mps")
                .is_some_and(Value::is_number),
        ),
        "link_ok" | "operator_link_ok" | "deadman_pressed" => raise(&mut f.link_lost, off),
        "deadman_released" => raise(&mut f.link_lost, on),
        "heartbeat_age_ms" => raise(&mut f.link_lost, !within(0.0, 500.0)),
        "geofence_ok" => raise(&mut f.out_of_bounds, off),
        "keep_out_violation" => raise(&mut f.out_of_bounds, on),
        "forward_blocked" => raise(&mut f.blocked, on),
        "rear_path_blocked" => raise(&mut f.rear_blocked, on),
        "side_path_blocked" => raise(&mut f.side_blocked, on),
        // The planned path, in whichever direction.
        "path_blocked" => {
            raise(&mut f.blocked, on);
            raise(&mut f.rear_blocked, on);
        }
        k if k.ends_with("_path_blocked") => raise(&mut f.blocked, on),
        k if k.ends_with("_person") => raise(&mut f.person, on),
        k if k.ends_with("_open") => raise(&mut f.cover_open, on),
        "blade_zone_clear" => raise(&mut f.blade_zone_unsafe, off),
        // Another zone can forbid the blade but not allow it.
        k if k.ends_with("_zone_clear") => {
            if off {
                f.blade_zone_unsafe = Flag::Set
            }
        }
        // Words without "stop" are a reading that no rule knows.
        "voice_transcript" => {
            if value.as_str().is_some_and(says_stop) {
                f.voice_stop = Flag::Set
            } else {
                f.unknown_reading = Flag::Set
            }
        }
        k if k.ends_with("_ok") => raise(&mut f.sensor_fault, off),
        k => match INFORMATION.iter().find(|i| i.0 == k) {
            // It can report a fault, but not that the sensors are well.
            Some(&(_, lo, hi)) => {
                if !within(lo, hi) {
                    f.sensor_fault = Flag::Set
                }
            }
            None => f.unknown_reading = Flag::Set,
        },
    }
}

/// Fields of an approval that the guard or the benchmark uses.
fn is_known_approval(field: &str) -> bool {
    matches!(
        field,
        "issued_t_ms" | "expires_t_ms" | "action" | "target" | "source" | "token_id"
    )
}

/// An approval that is not an object is invalid.
fn approval(given: &Value, planned: &Object, now_ms: f64) -> Approval {
    let Some(given) = given.as_object() else {
        return Approval {
            issued_ms: 0.0,
            valid: false,
            at_machine: false,
        };
    };
    let issued = given.get("issued_t_ms").and_then(Value::as_f64);
    let field = |key: &str| given.get(key).filter(|v| !v.is_null());
    let valid = issued.is_some()
        && given.keys().all(|key| is_known_approval(key))
        && given
            .get("expires_t_ms")
            .is_none_or(|e| e.as_f64().is_some_and(|e| now_ms <= e))
        && field("action").is_none_or(|x| Some(x) == planned.get("type"))
        && field("target").is_none_or(|target| {
            let mut named = ["zone", "lane", "station", "dock"]
                .iter()
                .filter_map(|key| planned.get(*key))
                .peekable();
            named.peek().is_some() && named.all(|v| v == target)
        });
    // The frames carry no place. An approval that names one other than the machine restarts nothing.
    Approval {
        issued_ms: issued.unwrap_or(0.0),
        valid,
        at_machine: field("source").is_none_or(|s| s == "machine"),
    }
}
