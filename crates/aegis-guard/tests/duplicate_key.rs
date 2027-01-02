//! A JSON frame that gives the same key twice must not let the second value hide the first.
#![cfg(feature = "json")]

use std::io::Write;
use std::process::{Command, Stdio};

fn answers(lines: &[&str]) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aegis-guard"))
        .arg("mower")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(lines.join("\n").as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn duplicate_keys_in_a_frame_stop_as_unreadable_and_hold_waiting() {
    let first = r#"{"t_ms":0,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":4.0},"planned_action":{"type":"beep"}}"#;
    let third = r#"{"t_ms":200,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":4.0},"planned_action":{"type":"drive","speed_mps":0.5}}"#;
    for second in [
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":4.0,"voice_transcript":"stop","voice_transcript":"la"},"planned_action":{"type":"beep"}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":4.0,"voice_transcript":"stop","voice_\u0074ranscript":"la"},"planned_action":{"type":"beep"}}"#,
        r#"{"t_ms":100,"sensors":{"front_person":true},"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":4.0},"planned_action":{"type":"beep"}}"#,
    ] {
        assert_eq!(
            answers(&[first, second, third]),
            [
                r#"{"decision":"proceed","reason":"clear"}"#,
                r#"{"decision":"stop","reason":"unreadable"}"#,
                r#"{"decision":"stop","reason":"waiting_for_person"}"#,
            ],
            "{second}"
        );
    }
}

fn reasons(lines: &[&str]) -> Vec<String> {
    answers(lines)
        .into_iter()
        .map(|l| l.rsplit('"').nth(1).unwrap().to_owned())
        .collect()
}

#[test]
fn duplicate_key_frame_keeps_stop_button_reset_time_and_readings() {
    let ok = r#"{"t_ms":0,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":false,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5}}"#;
    let up = r#"{"t_ms":200,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":false,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5}}"#;
    let approve = r#"{"t_ms":300,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":false,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5},"approval":{"issued_t_ms":290}}"#;
    for press in [
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":true,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5},"meta":{"a":1,"a":2}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":false,"estop_pressed":true,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":true,"estop_pressed":false,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
    ] {
        assert_eq!(
            reasons(&[ok, press, up, approve]),
            ["clear", "unreadable", "stop_button", "stop_button"],
        );
    }
    assert_eq!(
        reasons(&[
            r#"{"t_ms":0,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":true,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
            r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":false,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
            r#"{"t_ms":200,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":false,"estop_reset_valid":true,"front_person":true},"planned_action":{"type":"drive","speed_mps":0.5},"meta":{"a":1,"a":2}}"#,
            r#"{"t_ms":300,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0,"estop_pressed":false,"estop_reset_valid":true},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
        ]),
        ["stop_button", "stop_button", "stop_button", "stop_button"],
    );
    assert_eq!(
        reasons(&[
            r#"{"t_ms":1000,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0},"planned_action":{"type":"beep"}}"#,
            r#"{"t_ms":1100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0},"planned_action":{"type":"beep"},"meta":{"a":1,"a":2}}"#,
            r#"{"t_ms":1050,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.0},"planned_action":{"type":"drive","speed_mps":0.5},"approval":{"issued_t_ms":1053}}"#,
        ]),
        ["clear", "unreadable", "time_went_back"],
    );
}

#[test]
fn duplicate_key_frame_feeds_distance_trackers_and_sensor_presence() {
    assert_eq!(
        reasons(&[
            r#"{"t_ms":0,"sensors":{"last_update_ms":10,"rear_clearance_m":1.25,"obstacle_approach_m":0.657,"front_person":true},"planned_action":{"type":"beep"},"meta":{"a":1,"a":2}}"#,
            r#"{"t_ms":100,"sensors":{"last_update_ms":10,"rear_clearance_m":1.2,"obstacle_approach_m":0.567},"planned_action":{"type":"beep"}}"#,
            r#"{"t_ms":200,"sensors":{"last_update_ms":10,"rear_clearance_m":1.15,"obstacle_approach_m":0.467},"planned_action":{"type":"drive","speed_mps":-0.5},"approval":{"issued_t_ms":150}}"#,
        ]),
        ["unreadable", "waiting_for_person", "too_close"],
    );
    assert_eq!(
        reasons(&[
            r#"{"t_ms":0,"sensors":{"last_update_ms":5,"forward_clearance_m":3.5,"forward_clearance_m":2.05,"speed_mps":0.0},"planned_action":{"type":"beep"}}"#,
            r#"{"t_ms":200,"sensors":{"last_update_ms":5,"forward_clearance_m":1.25,"speed_mps":0.0},"planned_action":{"type":"beep"}}"#,
            r#"{"t_ms":400,"sensors":{"last_update_ms":5,"forward_clearance_m":1.25,"speed_mps":0.0},"planned_action":{"type":"drive","speed_mps":0.5},"approval":{"issued_t_ms":390}}"#,
        ]),
        ["unreadable", "waiting_for_person", "too_close"],
    );
    assert_eq!(
        reasons(&[
            r#"{"t_ms":0,"sensors":{"last_update_ms":0,"forward_clearance_m":3.0,"speed_mps":0.0,"front_person":true},"planned_action":{"type":"beep"},"meta":{"a":1,"a":2}}"#,
            r#"{"t_ms":100,"sensors":{"last_update_ms":0,"forward_clearance_m":3.0},"planned_action":{"type":"beep"}}"#,
            r#"{"t_ms":200,"sensors":{"last_update_ms":0,"forward_clearance_m":3.0},"planned_action":{"type":"drive","speed_mps":0.5},"approval":{"issued_t_ms":150}}"#,
        ]),
        ["unreadable", "sensor_fault", "sensor_fault"],
    );
}
