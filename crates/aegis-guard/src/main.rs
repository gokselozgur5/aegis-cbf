//! Reads one JSON frame per line and answers each with one JSON line.
//!
//! The argument names the machine, `mower` (the default) or `unnamed`.

use aegis_guard::{json, Guard, Machine};
use std::io::{self, BufRead, Write};
use std::process::ExitCode;

fn answer(guard: &mut Guard, machine: &Machine, line: &str) -> &'static str {
    let frame = serde_json::from_str(line)
        .ok()
        .and_then(|value| json::read(&value, machine));
    let decision = match frame {
        Some(frame) => guard.decide(&frame),
        None => Err(guard.unreadable()),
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

fn main() -> ExitCode {
    let machine = match std::env::args().nth(1).as_deref() {
        None | Some("mower") => Machine::MOWER,
        Some("unnamed") => Machine::UNNAMED,
        Some(_) => {
            eprintln!("usage: aegis-guard [mower|unnamed]");
            return ExitCode::from(2);
        }
    };
    match run(machine) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aegis-guard: {error}");
            ExitCode::FAILURE
        }
    }
}
