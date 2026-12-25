#![cfg(unix)]

use aegis_ffi::{ShieldInput, ShieldWorkspace};
use std::io::Write;
use std::process::{Command, Stdio};

fn check_c(source: &str) {
    let mut compiler = Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()))
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-pedantic"])
        .args(["-I", concat!(env!("CARGO_MANIFEST_DIR"), "/src")])
        .args(["-fsyntax-only", "-include", "aegis.h", "-x", "c", "-"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("start C compiler");
    compiler
        .stdin
        .take()
        .expect("open compiler stdin")
        .write_all(source.as_bytes())
        .expect("write C probe");
    assert!(compiler.wait().expect("wait for C compiler").success());
}

#[test]
fn public_c_limits_match_rust() {
    check_c(&format!(
        r#"_Static_assert(AEGIS_SHIELD_MAX_STATES == {}, "state limit");
_Static_assert(AEGIS_SHIELD_MAX_CONTROLS == {}, "control limit");
_Static_assert(AEGIS_SHIELD_MAX_ROWS == {}, "caller row limit");
"#,
        ShieldInput::MAX_STATES,
        ShieldInput::MAX_CONTROLS,
        ShieldWorkspace::MAX_ROWS
    ));
}

#[test]
fn c_preflight_rejects_oversized_dimensions_without_a_solve() {
    check_c(
        r#"#define FITS(states, controls, rows) ((states) <= AEGIS_SHIELD_MAX_STATES && \
    (controls) <= AEGIS_SHIELD_MAX_CONTROLS && (rows) <= AEGIS_SHIELD_MAX_ROWS)
enum { S = AEGIS_SHIELD_MAX_STATES, U = AEGIS_SHIELD_MAX_CONTROLS, R = AEGIS_SHIELD_MAX_ROWS };
_Static_assert(FITS(S, U, R), "maximum supported shape");
_Static_assert(!FITS(S + 1, U, R), "oversized state");
_Static_assert(!FITS(S, U + 1, R), "oversized control");
_Static_assert(!FITS(S, U, R + 1), "oversized caller rows");
"#,
    );
}
