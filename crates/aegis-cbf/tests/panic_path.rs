//! The control filter for one to four controls is linked for a microcontroller with a
//! panic handler that calls a symbol nobody defines. Unused sections are
//! dropped, so the link succeeds only if no path from the filter to a panic is
//! left in the machine code. The reference is the linker, not this crate.

use std::path::{Path, PathBuf};
use std::process::Command;

const TARGET: &str = "thumbv7em-none-eabihf";
const SYMBOL: &str = "undefined symbol: a_panic_is_reachable";
const PROBE: &str = r#"
#![no_std]
#![no_main]
use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;
use core::ptr::read_volatile;
extern "C" { fn a_panic_is_reachable() -> !; }
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! { unsafe { a_panic_is_reachable() } }

const N: usize = CONTROLS;
const M: usize = ROWS;
#[no_mangle]
pub unsafe extern "C" fn probe(
    problem: *const QpProblem<N, M>, limits: *const [ColVec<N>; 3], budgets: *const [usize; 2],
) -> f64 {
    let ([lower, upper, braking], [first, second]) = (read_volatile(limits), read_volatile(budgets));
    BODY
    let Ok(filter) = BrakingFilter::new(lower, upper, braking) else { return -1.0 };
    match filter.filter(&Mat { data: [[0.0]; N] }, read_volatile(problem), first, second) {
        FilterOutcome::Optimal(control) => control.data[0][0],
        FilterOutcome::FallbackBraking { control, .. } => control.data[0][0],
    }
}
"#;

fn rustc(directory: &Path, units: usize, arguments: &[&str]) -> Result<(), String> {
    let output = Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into()))
        .current_dir(directory)
        .args(["--edition=2021", "--target", TARGET, "-L", "."])
        .args(["--extern=aegis_linalg", "--extern=aegis_qp"])
        .args(["--extern=aegis_cbf", "-Cpanic=abort", "-Copt-level=3"])
        .arg(format!("-Ccodegen-units={units}"))
        .args(arguments)
        .output()
        .expect("launch rustc");
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    output.status.success().then_some(()).ok_or(errors)
}

fn link(controls: usize, rows: usize, units: usize, body: &str) -> Result<(), String> {
    let directory = std::env::temp_dir().join(format!(
        "aegis-panic-path-{controls}-{rows}-{units}-{}-{}",
        body.len(),
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let crates: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for (library, package) in [
        ("aegis_linalg", "aegis-linalg"),
        ("aegis_qp", "aegis-qp"),
        ("aegis_cbf", "aegis-cbf"),
    ] {
        let source = crates.join(package).join("src/lib.rs");
        let source = source.to_str().unwrap();
        rustc(
            &directory,
            units,
            &["--crate-type=lib", "--crate-name", library, source],
        )
        .unwrap();
    }
    std::fs::write(
        directory.join("probe.rs"),
        PROBE
            .replace("CONTROLS", &controls.to_string())
            .replace("ROWS", &rows.to_string())
            .replace("BODY", body),
    )
    .unwrap();
    let linked = rustc(&directory, units, &["-Clink-arg=--entry=probe", "probe.rs"]);
    std::fs::remove_dir_all(&directory).unwrap();
    linked
}

#[test]
fn no_panic_is_reachable_from_the_filter() {
    // The last shape is the one of the C interface. One unit is what the stack
    // test measures, sixteen is what a release build uses by default.
    let shapes = [(1, 2), (1, 3), (2, 4), (2, 6), (3, 9), (4, 12), (4, 16)];
    for (controls, rows) in shapes {
        for units in [1, 16] {
            if let Err(errors) = link(controls, rows, units, "") {
                assert!(errors.contains(SYMBOL), "{errors}");
                panic!("{controls} controls, {rows} rows, {units} units: a panic is reachable");
            }
        }
    }
}

#[test]
fn the_link_is_refused_when_a_panic_is_reachable() {
    let unchecked = "let first = [first, second][second];";
    let errors = link(1, 3, 1, unchecked).unwrap_err();
    assert!(errors.contains(SYMBOL), "{errors}");
}

#[test]
fn library_code_may_not_call_what_panics() {
    let lint = "#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]";
    for package in ["linalg", "qp", "cbf", "envelopes", "ffi", "geom", "mpc"] {
        let path = format!("../aegis-{package}/src/lib.rs");
        let library = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        let source = std::fs::read_to_string(library).unwrap();
        assert!(source.lines().any(|line| line == lint), "{package}");
    }
}
