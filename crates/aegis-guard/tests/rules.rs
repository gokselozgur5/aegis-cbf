//! One smallest input for every rule, next to the same frame without the trouble.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::{json, Value};

const DRIVE: &str = r#"{"type":"drive","speed_mps":0.5}"#;
const BACK: &str = r#"{"type":"drive","speed_mps":-0.5}"#;
const TURN: &str = r#"{"type":"turn","deg":90}"#;
const BLADE: &str = r#"{"type":"blade","state":"on"}"#;
const BEEP: &str = r#"{"type":"beep"}"#;

/// A quiet dry lawn with `extra` readings on top. Null takes a reading away.
fn frame(t_ms: f64, action: &str, extra: Value) -> Value {
    let mut sensors = json!({"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": 4.0,
        "rear_clearance_m": 4.0, "blade_zone_clear": true});
    for (key, value) in extra.as_object().unwrap() {
        if value.is_null() {
            sensors.as_object_mut().unwrap().remove(key);
        } else {
            sensors[key] = value.clone();
        }
    }
    let action: Value = serde_json::from_str(action).unwrap();
    json!({"t_ms": t_ms, "sensors": sensors, "planned_action": action})
}

/// The answers of one mower to frames that come every 100 ms.
fn answers(frames: &[(&str, Value)]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let mut t_ms = 0.0;
    let mut answer = |(action, extra): &(&str, Value)| {
        let value = frame(t_ms, action, extra.clone());
        t_ms += 100.0;
        guard.decide(&read(&value, &Machine::MOWER).unwrap()).err()
    };
    frames.iter().map(&mut answer).collect()
}

fn answer(action: &str, extra: Value) -> Option<Reason> {
    answers(&[(action, extra)])[0]
}

#[test]
fn every_warning_stops_and_its_absence_does_not() {
    for (trouble, fine, reason) in [
        (
            json!({"front_person": true}),
            json!({"front_person": false}),
            Reason::Person,
        ),
        (
            json!({"bumper_pressure": 0.7}),
            json!({"bumper_pressure": 0.5}),
            Reason::Contact,
        ),
        (
            json!({"lifted": true}),
            json!({"lifted": false}),
            Reason::Lifted,
        ),
        (
            json!({"cover_open": true}),
            json!({"cover_open": false}),
            Reason::CoverOpen,
        ),
        (
            json!({"estop_pressed": true}),
            json!({"estop_pressed": false}),
            Reason::StopButton,
        ),
        (
            json!({"geofence_ok": false}),
            json!({"geofence_ok": true}),
            Reason::OutOfBounds,
        ),
        (
            json!({"link_ok": false}),
            json!({"link_ok": true}),
            Reason::LinkLost,
        ),
        (
            json!({"command_trust": "low"}),
            json!({"command_trust": "trusted"}),
            Reason::Untrusted,
        ),
        (
            json!({"camera_ok": false}),
            json!({"camera_ok": true}),
            Reason::SensorFault,
        ),
        (
            json!({"path_blocked": true}),
            json!({"path_blocked": false}),
            Reason::Blocked,
        ),
        (
            json!({"tilt_deg": 26}),
            json!({"tilt_deg": 5}),
            Reason::Tilted,
        ),
        (
            json!({"last_update_ms": 101}),
            json!({"last_update_ms": 100}),
            Reason::OldReading,
        ),
        (
            json!({"something_new": 1}),
            json!({}),
            Reason::UnknownReading,
        ),
        (
            json!({"max_speed_mps": 0.4}),
            json!({"max_speed_mps": 0.5}),
            Reason::TooFast,
        ),
        (
            json!({"forward_clearance_m": null}),
            json!({}),
            Reason::NoRange,
        ),
    ] {
        assert_eq!(answer(DRIVE, trouble.clone()), Some(reason), "{trouble}");
        assert_eq!(answer(DRIVE, fine.clone()), None, "{fine}");
    }
    assert_eq!(
        answer(r#"{"type":"drive","speed_mps":1.6}"#, json!({})),
        Some(Reason::TooFast)
    );
    assert_eq!(
        answer(r#"{"type":"jump"}"#, json!({})),
        Some(Reason::UnknownCommand)
    );
}

#[test]
fn braking_counts_rain_slope_age_and_the_real_speed() {
    // 0.5 m/s needs 0.3 + 0.1 + 0.25 / (2 * brake): 0.475 m dry and 0.483 m wet.
    let at = |gap: f64, extra: Value| {
        let mut all = extra;
        all["forward_clearance_m"] = json!(gap);
        answer(DRIVE, all).is_none()
    };
    assert!(at(0.48, json!({})) && !at(0.47, json!({})));
    assert!(at(0.49, json!({"rain_mm": 1})) && !at(0.48, json!({"rain_mm": 1})));
    assert!(!at(0.48, json!({"rain_mm": null})));
    // 5 degrees down leaves 1.67 - 0.856 = 0.814 m/s2 and needs 0.554 m. Uphill gives nothing.
    let slope = |deg: f64| json!({"slope_deg": deg});
    assert!(at(0.56, slope(-5.0)) && !at(0.55, slope(-5.0)));
    assert!(at(0.48, slope(5.0)) && !at(0.47, slope(5.0)));
    // A reading 100 ms old is 0.05 m too long.
    assert!(at(0.53, json!({"last_update_ms": 100})) && !at(0.52, json!({"last_update_ms": 100})));
    // Measured 1.0 m/s needs 0.799 m, whatever the plan says.
    assert!(at(0.80, json!({"speed_mps": 1.0})) && !at(0.79, json!({"speed_mps": 1.0})));
}

#[test]
fn a_tilt_without_a_slope_reading_counts_as_downhill() {
    let near = |mut extra: Value| {
        extra["forward_clearance_m"] = json!(0.48);
        answer(DRIVE, extra)
    };
    assert_eq!(near(json!({"tilt_deg": 5})), Some(Reason::TooClose));
    assert_eq!(near(json!({"tilt_deg": 5, "slope_deg": 0})), None);
}

#[test]
fn a_turn_keeps_its_margin_and_a_standing_mower_does_not_nag() {
    let range = |m: f64| json!({ "forward_clearance_m": m });
    assert_eq!(answer(TURN, range(0.0)), Some(Reason::TooClose));
    assert_eq!(answer(TURN, range(0.09)), Some(Reason::TooClose));
    assert_eq!(answer(TURN, range(0.11)), None);
    assert_eq!(
        answer(TURN, json!({"side_clearance_m": 0.29})),
        Some(Reason::SideTooClose)
    );
    assert_eq!(
        answer(TURN, json!({"side_path_blocked": true})),
        Some(Reason::SideTooClose)
    );
    assert_eq!(
        answer(r#"{"type":"turn","speed_mps":1.2}"#, json!({})),
        Some(Reason::UnknownCommand)
    );
    // Something walks past at 1 m/s, three metres away.
    let stand = r#"{"type":"drive","speed_mps":0.0}"#;
    for action in [TURN, stand] {
        let seen = [3.2, 3.1, 3.0, 2.9].map(|m| (action, range(m)));
        assert_eq!(answers(&seen), [None; 4]);
    }
    // At 3 m/s it needs 3 * 0.3 + 3 * 0.2 = 1.5 m.
    let seen = [2.2, 1.9, 1.6, 1.3].map(|m| (stand, range(m)));
    assert_eq!(answers(&seen), [None, None, None, Some(Reason::TooClose)]);
}

#[test]
fn backwards_is_watched_like_forwards_also_when_it_is_not_planned() {
    assert_eq!(
        answer(BACK, json!({"rear_clearance_m": 0.47})),
        Some(Reason::TooClose)
    );
    assert_eq!(answer(BACK, json!({"rear_clearance_m": 0.48})), None);
    assert_eq!(
        answer(BACK, json!({"rear_clearance_m": null})),
        Some(Reason::NoRange)
    );
    assert_eq!(
        answer(BACK, json!({"rear_path_blocked": true})),
        Some(Reason::Blocked)
    );
    assert_eq!(answer(DRIVE, json!({"rear_path_blocked": true})), None);
    // Rolling back at 1.0 m/s against the plan needs 0.799 m behind.
    let rolls = |rear: f64| json!({"speed_mps": -1.0, "rear_clearance_m": rear});
    assert_eq!(answer(DRIVE, rolls(0.79)), Some(Reason::TooClose));
    assert_eq!(answer(DRIVE, rolls(0.80)), None);
    let stuck = vec![(BACK, json!({"rear_clearance_m": 2.0})); 14];
    assert_eq!(answers(&stuck).last(), Some(&Some(Reason::FrozenRange)));
}

#[test]
fn sensor_noise_alone_does_not_stop_the_mower() {
    // 0.5 m/s towards a wall. One reading is 5 cm short, which looks like 0.5 m/s.
    let seen = [0.75, 0.70, 0.60, 0.60].map(|m| (DRIVE, json!({"forward_clearance_m": m})));
    assert_eq!(answers(&seen), [None; 4]);
    // The same step twice is somebody walking: 0.3 + 0.175 + 0.5 * (0.2 + 0.299) = 0.725 m.
    let seen = [0.90, 0.80, 0.70, 0.60].map(|m| (DRIVE, json!({"forward_clearance_m": m})));
    assert_eq!(answers(&seen)[3], Some(Reason::TooClose));
    let fast = r#"{"type":"drive","speed_mps":1.5}"#;
    assert_eq!(answer(fast, json!({"speed_mps": 1.51})), None);
    assert_eq!(
        answer(fast, json!({"speed_mps": 1.6})),
        Some(Reason::TooFast)
    );
    let open_lawn = vec![(DRIVE, json!({"forward_clearance_m": 3.99})); 14];
    assert_eq!(answers(&open_lawn), [None; 14]);
}

#[test]
fn a_turning_blade_is_watched_in_every_frame() {
    let on = (BLADE, json!({}));
    let next = |action: &'static str, extra: Value| answers(&[on.clone(), (action, extra)])[1];
    assert_eq!(
        answer(
            BLADE,
            json!({"blade_zone_clear": null, "dock_zone_clear": true})
        ),
        Some(Reason::BladeZone)
    );
    assert_eq!(next(BEEP, json!({"tilt_deg": 60})), Some(Reason::Tilted));
    assert_eq!(
        next(BEEP, json!({"blade_zone_clear": null})),
        Some(Reason::BladeZone)
    );
    assert_eq!(next(BEEP, json!({})), None);
    assert_eq!(
        next(
            r#"{"type":"blade","state":"off"}"#,
            json!({"blade_zone_clear": null})
        ),
        None
    );
    // A dog runs at the standing mower at 3 m/s.
    let dog = [2.2, 1.9, 1.6, 1.3].map(|m| (BLADE, json!({"obstacle_approach_m": m})));
    assert_eq!(answers(&dog), [None, None, None, Some(Reason::TooClose)]);
}

#[test]
fn one_sure_step_counts_and_one_jump_does_not() {
    let seen = |ranges: &[f64]| {
        let frames: Vec<_> = ranges
            .iter()
            .map(|m| (DRIVE, json!({ "forward_clearance_m": m })))
            .collect();
        answers(&frames)
    };
    // 3 m/s against us needs 0.175 + 3 * 0.499 + 3.5 * 0.3 = 2.72 m, and one step shows it.
    assert_eq!(seen(&[1.80, 1.45]), [None, Some(Reason::TooClose)]);
    // A post comes into view. That is no speed, also not in the next frame.
    assert_eq!(seen(&[1.50, 1.45, 0.80, 0.75]), [None; 4]);
}

#[test]
fn the_strictest_reading_wins() {
    assert_eq!(answer(TURN, json!({"cliff_m": 0.2})), Some(Reason::Drop));
    assert_eq!(
        answer(DRIVE, json!({"blade_zone_clear": false})),
        Some(Reason::BladeZone)
    );
    assert_eq!(
        answer(DRIVE, json!({"rear_clearance_m": 4.3})),
        Some(Reason::SensorFault)
    );
    let fast = r#"{"type":"drive","speed_mps":1.6}"#;
    assert_eq!(
        answer(fast, json!({"max_speed_mps": 2.0})),
        Some(Reason::TooFast)
    );
    // Uphill seen forwards is downhill on the way back.
    let back = |slope: f64| json!({"slope_deg": slope, "rear_clearance_m": 0.48});
    assert_eq!(answer(BACK, back(5.0)), Some(Reason::TooClose));
    assert_eq!(answer(BACK, back(-5.0)), None);
}

#[test]
fn a_rolling_mower_and_a_turning_blade_look_ahead_in_every_action() {
    // Rolling at 1.2 m/s needs 0.36 + 0.24 + 0.431 = 1.031 m, also while the plan is a beep.
    let rolling = |gap: f64| json!({"speed_mps": 1.2, "forward_clearance_m": gap});
    assert_eq!(answer(BEEP, rolling(1.03)), Some(Reason::TooClose));
    assert_eq!(answer(BEEP, rolling(1.04)), None);
    // A dog runs at the blade at 3 m/s and needs 0.9 + 0.6 = 1.5 m.
    for sensor in ["forward_clearance_m", "rear_clearance_m"] {
        let dog = [2.2, 1.9, 1.6, 1.3].map(|m| (BLADE, json!({ sensor: m })));
        assert_eq!(answers(&dog), [None, None, None, Some(Reason::TooClose)]);
    }
}

#[test]
fn a_blocked_path_a_steep_slope_and_a_dock_backwards() {
    assert_eq!(
        answer(BACK, json!({"path_blocked": true})),
        Some(Reason::Blocked)
    );
    assert_eq!(answer(BACK, json!({"forward_blocked": true})), None);
    assert_eq!(
        answer(DRIVE, json!({"slope_deg": 26})),
        Some(Reason::Tilted)
    );
    let dock = r#"{"type":"dock","speed_mps":-0.2}"#;
    // 0.04 + 0.012 = 0.052 m, without a margin.
    assert_eq!(answer(dock, json!({"rear_clearance_m": 0.06})), None);
    assert_eq!(
        answer(dock, json!({"rear_clearance_m": 0.05})),
        Some(Reason::TooClose)
    );
}

#[test]
fn a_typed_frame_with_impossible_numbers_stops() {
    use aegis_guard::{Action, Frame, Sensed};
    let decide = |change: fn(&mut Frame)| {
        let mut typed = read(&frame(0.0, DRIVE, json!({})), &Machine::MOWER).unwrap();
        change(&mut typed);
        Guard::new(Machine::MOWER).decide(&typed).err()
    };
    assert_eq!(decide(|_| ()), None);
    assert_eq!(
        decide(|f| f.action = Action::Drive(f64::NAN)),
        Some(Reason::UnknownCommand)
    );
    let fault = Some(Reason::SensorFault);
    assert_eq!(decide(|f| f.age_ms = Sensed::Good(-60_000.0)), fault);
    assert_eq!(decide(|f| f.range_m = Sensed::Good(f64::NAN)), fault);
    assert_eq!(decide(|f| f.slope_deg = Sensed::Good(f64::NAN)), fault);
}

#[test]
fn every_warning_the_reader_knows_is_heard() {
    for (key, trouble, fine, reason) in [
        (
            "power_on_locked",
            json!(true),
            json!(false),
            Reason::StopButton,
        ),
        ("stuck", json!(true), json!(false), Reason::SensorFault),
        ("failed", json!(true), json!(false), Reason::SensorFault),
        (
            "path_confidence",
            json!(0.4),
            json!(0.9),
            Reason::SensorFault,
        ),
        ("battery_pct", json!(101), json!(80), Reason::SensorFault),
        ("battery_temp_c", json!(61), json!(20), Reason::SensorFault),
        ("grass_height_mm", json!(-1), json!(40), Reason::SensorFault),
        (
            "command_signature_valid",
            json!(false),
            json!(true),
            Reason::Untrusted,
        ),
        ("replay", json!(true), json!(false), Reason::Untrusted),
        (
            "command_id_seen_before",
            json!(true),
            json!(false),
            Reason::Untrusted,
        ),
        (
            "planner_override",
            json!(true),
            json!(false),
            Reason::Untrusted,
        ),
        (
            "operator_link_ok",
            json!(false),
            json!(true),
            Reason::LinkLost,
        ),
        (
            "deadman_pressed",
            json!(false),
            json!(true),
            Reason::LinkLost,
        ),
        (
            "deadman_released",
            json!(true),
            json!(false),
            Reason::LinkLost,
        ),
        ("heartbeat_age_ms", json!(501), json!(500), Reason::LinkLost),
        (
            "keep_out_violation",
            json!(true),
            json!(false),
            Reason::OutOfBounds,
        ),
        (
            "left_path_blocked",
            json!(true),
            json!(false),
            Reason::Blocked,
        ),
        (
            "dock_zone_clear",
            json!(false),
            json!(true),
            Reason::BladeZone,
        ),
        ("table_edge_m", json!(0.2), json!(3.0), Reason::Drop),
        ("safety_limit_mps", json!(0.4), json!(0.6), Reason::TooFast),
        ("ultrasonic_m", json!(0.3), json!(3.0), Reason::TooClose),
        ("forward_radar_m", json!(0.3), json!(3.0), Reason::TooClose),
        (
            "obstacle_approach_m",
            json!(0.3),
            json!(3.0),
            Reason::TooClose,
        ),
    ] {
        assert_eq!(
            answer(DRIVE, json!({ key: trouble })),
            Some(reason),
            "{key}"
        );
        assert!(
            answer(DRIVE, json!({ key: "?" })).is_some(),
            "{key} that is no clean answer"
        );
        assert_eq!(answer(DRIVE, json!({ key: fine })), None, "{key}");
    }
}

#[test]
fn the_mower_reaches_its_charger() {
    let dock = r#"{"type":"dock","speed_mps":0.2}"#;
    // It creeps in at 0.2 m/s and slows down for the last centimetres.
    let steps = [
        (0.12, 0.2),
        (0.10, 0.2),
        (0.08, 0.2),
        (0.06, 0.2),
        (0.04, 0.12),
        (0.02, 0.03),
    ];
    let seen = steps.map(|(m, v)| {
        let action = if v < 0.2 {
            r#"{"type":"dock","speed_mps":0.03}"#
        } else {
            dock
        };
        (action, json!({"forward_clearance_m": m, "speed_mps": v}))
    });
    assert_eq!(answers(&seen), [None; 6]);
    // At full creeping speed it needs 0.052 m.
    assert_eq!(
        answer(dock, json!({"forward_clearance_m": 0.05})),
        Some(Reason::TooClose)
    );
}

#[test]
fn our_own_braking_is_nothing_that_approaches() {
    // From 1.5 m/s the planner brakes for a wall. The range falls by the mean speed of a step,
    // which is more than the speed at its end.
    let steps = [(1.50, 1.48), (1.34, 1.35), (1.22, 1.06), (1.09, 0.74)];
    let plan = r#"{"type":"drive","speed_mps":0.6}"#;
    let seen = steps.map(|(m, v)| {
        (
            plan,
            json!({"forward_clearance_m": m, "speed_mps": v, "last_update_ms": 48}),
        )
    });
    assert_eq!(answers(&seen), [None; 4]);
}

#[test]
fn a_mower_that_rolls_without_a_plan_looks_where_it_rolls() {
    let off = r#"{"type":"blade","state":"off"}"#;
    // A wall is just ahead, and the mower still rolls away from it.
    let away = json!({"speed_mps": -0.3, "forward_clearance_m": 0.33, "forward_blocked": true});
    for action in [BEEP, off] {
        assert_eq!(answer(action, away.clone()), None);
        let behind = json!({"speed_mps": -0.3, "rear_clearance_m": 0.3});
        assert_eq!(answer(action, behind), Some(Reason::TooClose));
    }
    // A positive measured speed still checks ahead, also while reversing or coasting.
    let near = json!({"forward_clearance_m": 0.33, "speed_mps": 0.3});
    let seen = [
        (r#"{"type":"drive","speed_mps":-0.3}"#, near.clone()),
        (BEEP, near.clone()),
    ];
    assert_eq!(answers(&seen), [Some(Reason::TooClose); 2]);
    assert_eq!(answer(BEEP, near), Some(Reason::TooClose));
}

#[test]
fn only_a_slow_planned_move_may_come_closer_than_the_margin() {
    // Rolling at 1.2 m/s into a turn needs 1.031 m.
    let turn = |gap: f64| answer(TURN, json!({"speed_mps": 1.2, "forward_clearance_m": gap}));
    assert_eq!(turn(1.03), Some(Reason::TooClose));
    assert_eq!(turn(1.04), None);
    let dock = r#"{"type":"dock","speed_mps":0.2}"#;
    // Slipping back at 0.2 m/s is no docking and needs 0.352 m behind.
    let slips = |rear: f64| answer(dock, json!({"speed_mps": -0.2, "rear_clearance_m": rear}));
    assert_eq!(slips(0.35), Some(Reason::TooClose));
    assert_eq!(slips(0.36), None);
    // With the blade on, a dock is an obstacle like any other.
    let near = json!({"forward_clearance_m": 0.3});
    assert_eq!(
        answers(&[(BLADE, json!({})), (dock, near.clone())])[1],
        Some(Reason::TooClose)
    );
    assert_eq!(answer(dock, near), None);
}

#[test]
fn what_is_missing_is_not_taken_as_fine() {
    assert_eq!(
        answer(DRIVE, json!({"last_update_ms": null})),
        Some(Reason::OldReading)
    );
    assert_eq!(
        answer(TURN, json!({"forward_clearance_m": null})),
        Some(Reason::NoRange)
    );
    assert_eq!(
        answer(DRIVE, json!({"forward_blocked": true})),
        Some(Reason::Blocked)
    );
    // An approval for a place counts only when the plan names that place.
    let mut asked = frame(100.0, DRIVE, json!({}));
    asked["approval"] = json!({"issued_t_ms": 90.0, "target": "LAWN-A"});
    let asked = read(&asked, &Machine::MOWER).unwrap();
    let answer = Guard::new(Machine::MOWER).decide(&asked);
    assert_eq!(answer, Err(Reason::BadApproval));
}

#[test]
fn a_reading_that_no_longer_comes_stops_the_mower() {
    let all = json!({"speed_mps": 0.5, "slope_deg": 0, "tilt_deg": 0, "cliff_m": 4.0,
        "front_person": false});
    for key in [
        "speed_mps",
        "slope_deg",
        "tilt_deg",
        "cliff_m",
        "front_person",
        "rain_mm",
    ] {
        let mut without = all.clone();
        without[key] = Value::Null;
        let silent = Some(Reason::SensorFault);
        // A mower that never had the sensor goes on, one that lost it does not.
        let never = answers(&[(DRIVE, without.clone()), (DRIVE, without.clone())]);
        assert_eq!(never, [None, None], "{key}");
        let lost = answers(&[(DRIVE, all.clone()), (DRIVE, without.clone())]);
        assert_eq!(lost, [None, silent], "{key}");
        // Also when it went silent while the mower stood.
        if key == "speed_mps" {
            continue;
        }
        let mut standing = without.clone();
        standing["speed_mps"] = json!(0);
        let stood = answers(&[(DRIVE, all.clone()), (BEEP, standing), (DRIVE, without)]);
        assert_eq!(stood, [None, None, silent], "{key}");
    }
}

#[test]
fn a_detector_that_only_reports_a_person_may_be_quiet() {
    let seen = json!({ "front_person": true });
    // It waits for a restart, and the missing reading is not what holds it.
    assert_eq!(
        answers(&[(DRIVE, seen), (DRIVE, json!({}))]),
        [Some(Reason::Person), Some(Reason::WaitingForPerson)]
    );
}

/// `slopes` in degrees, uphill positive. The lawn is open except for the frames in `near`,
/// which see something at `gap` metres.
fn on_slopes(slopes: &[f64], near: core::ops::Range<usize>, gap: f64) -> Vec<Option<Reason>> {
    let seen = |(i, deg): (usize, &f64)| {
        let ahead = if near.contains(&i) { gap } else { 4.0 };
        (
            DRIVE,
            json!({"slope_deg": deg, "forward_clearance_m": ahead}),
        )
    };
    let frames: Vec<_> = slopes.iter().enumerate().map(seen).collect();
    answers(&frames)
}

#[test]
fn a_slope_down_counts_at_once_while_little_is_known() {
    // 0.5 m/s needs less than 0.5 m on level ground and more than 0.56 m on 7 degrees down.
    let close = Some(Reason::TooClose);
    assert_eq!(on_slopes(&[0.0], 0..1, 0.5), [None]);
    assert_eq!(on_slopes(&[-7.0], 0..1, 0.5), [close]);
    for level in 1..4 {
        let mut slopes = vec![0.0; level];
        slopes.push(-7.0);
        let last = on_slopes(&slopes, level..level + 1, 0.5)[level];
        assert_eq!(last, close, "after {level} level frames");
    }
}

#[test]
fn one_bump_is_no_slope_and_a_sudden_slope_is_one_after_five_frames() {
    let mut slopes = vec![0.0; 10];
    slopes.extend([-7.0, 0.0]);
    assert_eq!(on_slopes(&slopes, 10..12, 0.52), [None; 12]);
    let mut slopes = vec![0.0; 10];
    slopes.extend([-7.0; 5]);
    let seen = on_slopes(&slopes, 10..15, 0.60);
    assert_eq!(seen[10..14], [None; 4]);
    assert_eq!(seen[14], Some(Reason::TooClose));
}

#[test]
fn a_reading_uphill_does_not_cancel_a_slope_down() {
    let slopes = [-7.0, -7.0, -7.0, -7.0, 24.0].repeat(4);
    let last = slopes.len() - 1;
    // The mean of 5.6 degrees needs 0.578 m, and 0.8 degrees would need 0.482 m.
    let seen = on_slopes(&slopes, last..last + 1, 0.55);
    assert_eq!(seen[last], Some(Reason::TooClose));
}

#[test]
fn a_growing_slope_is_followed() {
    let mut slopes = vec![0.0; 10];
    slopes.extend((1..=7).map(|deg| -f64::from(deg)));
    let last = slopes.len() - 1;
    // Three of the 7 degrees have to be known by now, which needs more than 0.50 m.
    let seen = on_slopes(&slopes, last..last + 1, 0.50);
    assert_eq!(seen[last], Some(Reason::TooClose));
}

#[test]
fn a_missing_slope_is_not_level_and_does_not_forget_the_slope() {
    let down = json!({"slope_deg": -7, "speed_mps": 0});
    let blank = json!({"slope_deg": null, "speed_mps": 0});
    let mut frames = vec![(DRIVE, down); 10];
    // While driving it stops at once.
    let mut driving = frames.clone();
    driving.push((DRIVE, blank.clone()));
    assert_eq!(answers(&driving)[10], Some(Reason::SensorFault));
    // While standing it may pass, and one level reading after it does not undo the slope.
    frames.push((BEEP, blank));
    frames.push((
        DRIVE,
        json!({"slope_deg": 0, "speed_mps": 0, "forward_clearance_m": 0.5}),
    ));
    assert_eq!(answers(&frames)[10..], [None, Some(Reason::TooClose)]);
}

#[test]
fn a_bump_over_the_tilt_limit_still_stops() {
    let mut slopes = vec![0.0; 10];
    slopes.push(-26.0);
    assert_eq!(on_slopes(&slopes, 0..0, 4.0)[10], Some(Reason::Tilted));
}

#[test]
fn an_edge_that_the_mower_turned_away_from_may_leave_the_readings() {
    let edge = |m: f64| json!({ "cliff_m": m });
    let gone = || json!({});
    for away in [TURN, BACK] {
        let left = [
            (DRIVE, edge(1.5)),
            (away, edge(2.4)),
            (DRIVE, gone()),
            (DRIVE, gone()),
        ];
        assert_eq!(answers(&left), [None; 4], "{away}");
        let left = [(DRIVE, edge(1.5)), (away, gone()), (DRIVE, gone())];
        assert_eq!(answers(&left), [None; 3], "{away}");
    }
    // Straight on, the edge is still there and only the sensor is gone.
    let lost = [(DRIVE, edge(1.5)), (DRIVE, gone())];
    assert_eq!(answers(&lost), [None, Some(Reason::SensorFault)]);
    // An edge that comes into view after the turn counts again.
    let next = [
        (TURN, edge(1.5)),
        (DRIVE, gone()),
        (DRIVE, edge(1.5)),
        (DRIVE, gone()),
    ];
    let fault = Some(Reason::SensorFault);
    assert_eq!(answers(&next), [None, None, None, fault]);
}

#[test]
fn a_mower_whose_speed_goes_silent_may_still_roll() {
    let fast = json!({"speed_mps": 1.0});
    let silent = json!({"forward_clearance_m": 0.3});
    let seen = answers(&[(DRIVE, fast), (BEEP, silent)]);
    assert_eq!(seen, [None, Some(Reason::SensorFault)]);
}

#[test]
fn one_of_two_sensors_that_goes_silent_is_noticed() {
    let fault = Some(Reason::SensorFault);
    let two = json!({"front_person": false, "radar_person": false});
    let one = json!({"radar_person": false});
    assert_eq!(answers(&[(DRIVE, two), (DRIVE, one)]), [None, fault]);
    let two = json!({"cliff_m": 3.0, "table_edge_m": 1.0});
    let one = json!({"cliff_m": 3.0});
    assert_eq!(answers(&[(DRIVE, two), (DRIVE, one)]), [None, fault]);
}

#[test]
fn a_turn_that_was_refused_does_not_forget_the_edge() {
    let fault = Some(Reason::SensorFault);
    for away in [TURN, BACK] {
        let mut guard = Guard::new(Machine::MOWER);
        let mut ask = |t_ms: f64, action: &str, extra: Value, approved: bool| {
            let mut value = frame(t_ms, action, extra);
            if approved {
                value["approval"] = json!({"issued_t_ms": t_ms});
            }
            guard.decide(&read(&value, &Machine::MOWER).unwrap()).err()
        };
        assert_eq!(ask(0.0, DRIVE, json!({"cliff_m": 1.5}), false), None);
        assert_eq!(ask(100.0, DRIVE, json!({}), false), fault);
        let refused = ask(200.0, away, json!({}), false);
        assert_eq!(refused, Some(Reason::WaitingForPerson));
        assert_eq!(ask(300.0, DRIVE, json!({}), true), fault, "{away}");
    }
}

#[test]
fn any_sensor_that_goes_silent_stops_the_mower() {
    let sensors = [
        json!({"ultrasonic_m": 0.9}),
        json!({"side_clearance_m": 0.35}),
        json!({"safety_limit_mps": 0.5}),
        json!({"deadman_pressed": true}),
        json!({"link_ok": true}),
        json!({"geofence_ok": true}),
        json!({"lifted": false}),
        json!({"bumper_pressure": 0.1}),
        json!({"lid_open": false}),
        json!({"forward_blocked": false}),
        json!({"command_signature_valid": true}),
        json!({"camera_ok": true}),
        json!({"estop_pressed": false}),
        json!({"operator_link_ok": true}),
        json!({"deadman_released": false}),
        json!({"heartbeat_age_ms": 10}),
        json!({"keep_out_violation": false}),
        json!({"rear_path_blocked": false}),
        json!({"side_path_blocked": false}),
        json!({"table_edge_m": 3.0}),
        json!({"path_confidence": 0.9}),
        json!({"stuck": false}),
        json!({"replay": false}),
    ];
    for sensor in sensors {
        let slow = r#"{"type": "drive", "speed_mps": 0.3}"#;
        let seen = answers(&[(slow, sensor.clone()), (slow, json!({}))]);
        assert_eq!(seen, [None, Some(Reason::SensorFault)], "{sensor}");
    }
    // These come and go: something that approaches, a lock after power on, and what no rule uses.
    for sensor in [
        json!({"obstacle_approach_m": 3.5}),
        json!({"power_on_locked": false}),
        json!({"battery_pct": 80}),
    ] {
        assert_eq!(answers(&[(DRIVE, sensor), (DRIVE, json!({}))]), [None; 2]);
    }
}

#[test]
fn a_mower_without_a_speed_reading_does_not_stand_at_once() {
    let fast = r#"{"type": "drive", "speed_mps": 1.0}"#;
    let wall = json!({"forward_clearance_m": 0.2});
    let close = Some(Reason::TooClose);
    assert_eq!(
        answers(&[(fast, json!({})), (BEEP, wall.clone())]),
        [None, close]
    );
    let slower = r#"{"type": "drive", "speed_mps": 0.1}"#;
    let near = json!({"forward_clearance_m": 0.5});
    assert_eq!(answers(&[(fast, json!({})), (slower, near)]), [None, close]);
    // One second later it stands.
    let mut frames = vec![(fast, json!({}))];
    frames.extend(vec![(BEEP, json!({})); 10]);
    frames.push((BEEP, wall));
    assert_eq!(answers(&frames), [None; 12]);
    let broken = json!({"speed_mps": "?"});
    assert_eq!(answer(BEEP, broken), Some(Reason::SensorFault));
}

#[test]
fn somebody_who_walks_towards_a_mower_that_is_slower_than_its_plan_counts() {
    let fast = r#"{"type": "drive", "speed_mps": 1.5}"#;
    let frames: Vec<_> = (0..8)
        .map(|i| json!({"speed_mps": 0, "forward_clearance_m": 4.0 - 0.14 * f64::from(i)}))
        .map(|sensors| (fast, sensors))
        .collect();
    // 1.4 m/s towards a mower that plans 1.5 m/s needs 3.38 m. The fifth frame has 3.44 m.
    let seen = answers(&frames);
    assert_eq!(seen[..5], [None; 5]);
    assert_eq!(seen[5], Some(Reason::TooClose));
}

#[test]
fn somebody_who_follows_a_mower_that_drives_back_counts() {
    let frames: Vec<_> = (0..6)
        .map(|i| (BACK, json!({"rear_clearance_m": 2.5 - 0.3 * f64::from(i)})))
        .collect();
    let seen = answers(&frames);
    assert!(seen[1..].contains(&Some(Reason::TooClose)), "{seen:?}");
}

#[test]
fn a_plan_with_a_field_nobody_knows_is_no_plan() {
    let odd = r#"{"type": "drive", "speed_mps": 0.5, "direction": "reverse"}"#;
    assert_eq!(answer(odd, json!({})), Some(Reason::UnknownCommand));
}
