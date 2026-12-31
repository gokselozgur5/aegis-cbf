//! The arguments of the program, which is all a manufacturer has to touch.
#![cfg(feature = "json")]
use std::io::Write;
use std::process::{Command, Stdio};

/// The exit code and the output for one frame on 10 degrees down.
fn run(arguments: &[&str]) -> (Option<i32>, String) {
    let mut program = Command::new(env!("CARGO_BIN_EXE_aegis-guard"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let frame = concat!(
        r#"{"t_ms":0,"sensors":{"last_update_ms":0,"rain_mm":0,"slope_deg":-10,"#,
        r#""forward_clearance_m":4.0},"planned_action":{"type":"drive","speed_mps":0.3}}"#
    );
    // A program that refuses its arguments may be gone before the frame arrives.
    let _ = writeln!(program.stdin.take().unwrap(), "{frame}");
    let done = program.wait_with_output().unwrap();
    (done.status.code(), String::from_utf8(done.stdout).unwrap())
}

#[test]
fn a_manufacturer_enters_two_measured_values() {
    let stop = r#"{"decision":"stop","reason":"too_steep"}"#;
    let go = r#"{"decision":"proceed","reason":"clear"}"#;
    for (arguments, answer) in [
        (&["mower"][..], stop),
        (&["mower", "wet_brake=2.5", "tested_slope=12"], go),
        (&["mower", "tested_slope=12", "wet_brake=2.5"], go),
        (&["mower", "wet_brake=2.5", "tested_slope=9"], stop),
    ] {
        assert_eq!(
            run(arguments),
            (Some(0), format!("{answer}\n")),
            "{arguments:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_no_text_stops_the_program() {
    use std::os::unix::ffi::OsStrExt;
    let odd = std::ffi::OsStr::from_bytes(b"mower\xff");
    let done = Command::new(env!("CARGO_BIN_EXE_aegis-guard"))
        .arg(odd)
        .output();
    assert_eq!(done.unwrap().status.code(), Some(2));
}

#[test]
fn a_value_that_is_missing_or_not_understood_stops_the_program() {
    for arguments in [
        &["mower", "wet_brake=2.5"][..],
        &["mower", "tested_slope=12"],
        &["mower", "wet_brake=2.5", "wet_brake=2.5"],
        &["mower", "wet_brake=2,5", "tested_slope=12"],
        &["mower", "wet_brake=2.5", "tested_slope=40"],
        &[
            "mower",
            "wet_brake=2.5",
            "tested_slope=12",
            "tested_slope=20",
        ],
        &["mower", "wet_brake=1.7", "tested_slope=12"],
        &["unnamed", "wet_brake=2.5", "tested_slope=12"],
        &["tractor"],
    ] {
        assert_eq!(run(arguments), (Some(2), String::new()), "{arguments:?}");
    }
}
