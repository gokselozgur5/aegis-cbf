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
