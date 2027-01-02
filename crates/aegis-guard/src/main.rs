//! Reads one JSON frame per line and answers each with one JSON line.
//!
//! The argument names the machine, `mower` (the default) or `unnamed`. After `mower` a
//! manufacturer enters what was measured, both values or none: `wet_brake=2.5 tested_slope=12`
//! for the weakest braking on level wet grass in m/s2 and the steepest slope tested in degrees.

use aegis_guard::{json, Guard, Machine};
use std::ffi::OsString;
use std::io::{self, BufRead, Write};
use std::process::ExitCode;

fn answer(guard: &mut Guard, machine: &Machine, line: &str) -> &'static str {
    let decision = match json::parse(line, machine) {
        Some(frame) => guard.decide(&frame),
        None => Err(match json::salvage(line, machine) {
            Some(frame) => guard.refuse(&frame),
            None => guard.unreadable(),
        }),
    };
    match decision {
        Ok(()) => "clear",
        Err(reason) => reason.name(),
    }
}

fn run(machine: Machine) -> io::Result<()> {
    let mut guard = Guard::new(machine);
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().split(b'\n') {
        let line = line?;
        let reason = answer(&mut guard, &machine, &String::from_utf8_lossy(&line));
        let decision = if reason == "clear" { "proceed" } else { "stop" };
        writeln!(output, r#"{{"decision":"{decision}","reason":"{reason}"}}"#)?;
        output.flush()?;
    }
    Ok(())
}

/// The machine the arguments describe, or nothing when they are not understood.
fn machine(arguments: &[OsString]) -> Option<Machine> {
    let words: Vec<&str> = arguments
        .iter()
        .map(|a| a.to_str())
        .collect::<Option<_>>()?;
    match words[..] {
        [] | ["mower"] => Some(Machine::MOWER),
        ["unnamed"] => Some(Machine::UNNAMED),
        ["mower", a, b] => {
            let value = |name: &str| {
                let text = [a, b].iter().find_map(|word| word.strip_prefix(name))?;
                text.strip_prefix('=')?.parse().ok()
            };
            Machine::measured(value("wet_brake")?, value("tested_slope")?)
        }
        _ => None,
    }
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(machine) = machine(&arguments) else {
        eprintln!("usage: aegis-guard [unnamed | mower [wet_brake=M/S2 tested_slope=DEGREES]]");
        return ExitCode::from(2);
    };
    match run(machine) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aegis-guard: {error}");
            ExitCode::FAILURE
        }
    }
}
