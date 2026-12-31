//! A line that the program cannot read stops the machine until a person restarts it.
#![cfg(feature = "json")]
use std::io::Write;
use std::process::{Command, Stdio};

/// The answers of the program to these lines, one per line.
fn answers(lines: &[&str]) -> Vec<String> {
    let mut program = Command::new(env!("CARGO_BIN_EXE_aegis-guard"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    program
        .stdin
        .take()
        .unwrap()
        .write_all(lines.join("\n").as_bytes())
        .unwrap();
    let done = program.wait_with_output().unwrap();
    let output = String::from_utf8(done.stdout).unwrap();
    output.lines().map(str::to_owned).collect()
}

#[test]
fn a_line_that_cannot_be_read_stops_the_mower_until_a_person_restarts_it() {
    let drive = |t_ms: u32| {
        format!(
            r#"{{"t_ms":{t_ms},"sensors":{{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":4.0}},"planned_action":{{"type":"drive","speed_mps":0.3}}}}"#
        )
    };
    let (first, third) = (drive(0), drive(200));
    for unreadable in ["not a frame", r#"{"t_ms":"soon"}"#, "[1, 2]", ""] {
        assert_eq!(
            answers(&[&first, unreadable, &third]),
            [
                r#"{"decision":"proceed","reason":"clear"}"#,
                r#"{"decision":"stop","reason":"unreadable"}"#,
                r#"{"decision":"stop","reason":"waiting_for_person"}"#,
            ],
            "{unreadable:?}"
        );
    }
}
