#![forbid(unsafe_code)]
#![cfg(unix)]

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Command, Output};

enum ProbeError {
    Io(io::Error),
    MissingNativeLibraries,
    MissingCases(Vec<&'static str>),
    DuplicateCase(String),
    UnexpectedCase(String),
    Command {
        stage: &'static str,
        output: Output,
    },
    Launch {
        stage: &'static str,
        error: io::Error,
    },
}

impl fmt::Debug for ProbeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "probe filesystem operation failed: {error}"),
            Self::MissingNativeLibraries => {
                formatter.write_str("rustc did not report its native static link flags")
            }
            Self::MissingCases(cases) => write!(formatter, "missing C cases: {}", cases.join(", ")),
            Self::DuplicateCase(case) => write!(formatter, "duplicate C case: {case}"),
            Self::UnexpectedCase(case) => write!(formatter, "unexpected C case or status: {case}"),
            Self::Launch { stage, error } => write!(formatter, "{stage}: {error}"),
            Self::Command { stage, output } => write!(
                formatter,
                "{stage} failed ({})\n{}{}",
                output.status,
                String::from_utf8_lossy(&output.stderr),
                String::from_utf8_lossy(&output.stdout),
            ),
        }
    }
}

impl From<io::Error> for ProbeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> io::Result<Self> {
        let root = std::env::temp_dir();
        for attempt in 0..128 {
            let path = root.join(format!("aegis-cprobe-{}-{attempt}", std::process::id()));
            match fs::DirBuilder::new().mode(0o700).create(&path) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                result => return result.map(|()| Self(path)),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(stage: &'static str, command: &mut Command) -> Result<Output, ProbeError> {
    let output = command
        .output()
        .map_err(|error| ProbeError::Launch { stage, error })?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(ProbeError::Command { stage, output })
    }
}

fn compiler(scratch: &Scratch) -> Command {
    let mut cc = Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()));
    cc.current_dir(&scratch.0)
        .env("TMPDIR", &scratch.0)
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-pedantic"])
        .arg("-I")
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"));
    cc
}

const ABI: &str = r#"
#include "aegis.h"
#define CHECK(expr) _Static_assert((expr), #expr)
#define OFFSET(type, field, bytes) CHECK(offsetof(type, field) == bytes)
CHECK(sizeof(AegisStatus) == 4); CHECK((AegisStatus)-1 < 0);
CHECK(AEGIS_STATUS_OPTIMAL == 0); CHECK(AEGIS_STATUS_FALLBACK == 1);
CHECK(AEGIS_STATUS_INVALID_INPUT == 2); CHECK(AEGIS_STATUS_INFEASIBLE == 3);
CHECK(AEGIS_STATUS_EXHAUSTED == 4);
CHECK(AEGIS_SHIELD_MAX_BUDGET == 1024);
CHECK(sizeof(ShieldWorkspace) == 808); CHECK(_Alignof(ShieldWorkspace) == 8);
OFFSET(ShieldWorkspace, h, 0);
OFFSET(ShieldWorkspace, c, 128);
OFFSET(ShieldWorkspace, a, 160);
OFFSET(ShieldWorkspace, b, 672);
OFFSET(ShieldWorkspace, active_rows, 800);
CHECK(sizeof(ShieldInput) == 168); CHECK(_Alignof(ShieldInput) == 8);
OFFSET(ShieldInput, state, 0);
OFFSET(ShieldInput, nominal, 32);
OFFSET(ShieldInput, lower, 64);
OFFSET(ShieldInput, upper, 96);
OFFSET(ShieldInput, braking, 128);
OFFSET(ShieldInput, phase_one_budget, 160);
OFFSET(ShieldInput, iteration_budget, 164);
int main(void) { return 0; }
"#;

#[test]
fn public_header_has_documented_abi() -> Result<(), ProbeError> {
    let scratch = Scratch::new()?;
    fs::write(scratch.0.join("abi.c"), ABI)?;
    run(
        "compile C ABI assertions",
        compiler(&scratch).args(["abi.c", "-o", "abi"]),
    )?;
    run(
        "execute C ABI probe",
        &mut Command::new(scratch.0.join("abi")),
    )?;
    Ok(())
}

fn rustc(scratch: &Scratch) -> Command {
    let mut rustc = Command::new(option_env!("RUSTC").unwrap_or("rustc"));
    rustc
        .current_dir(&scratch.0)
        .args(["--edition=2021", "-L", "dependency=."])
        .env("TMPDIR", &scratch.0);
    rustc
}

fn compile_rust_libraries(scratch: &Scratch) -> Result<(), ProbeError> {
    // Compile the current sources in dependency order. Cargo's artifact names
    // and build directory layout are independent of this host C probe.
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    for (name, dependencies) in [
        ("aegis-linalg", &[][..]),
        ("aegis-qp", &["aegis_linalg"][..]),
        ("aegis-cbf", &["aegis_linalg", "aegis_qp"][..]),
        ("aegis-ffi", &["aegis_linalg", "aegis_qp", "aegis_cbf"][..]),
    ] {
        let mut rustc = rustc(scratch);
        rustc
            .args(["--crate-type=rlib", "--crate-name"])
            .arg(name.replace('-', "_"))
            .arg(crates.join(name).join("src/lib.rs"));
        for dependency in dependencies {
            rustc.args(["--extern", &format!("{dependency}=lib{dependency}.rlib")]);
        }
        run(name, &mut rustc)?;
    }
    Ok(())
}

fn link_caller(scratch: &Scratch) -> Result<(), ProbeError> {
    fs::write(
        scratch.0.join("archive.rs"),
        "pub use aegis_ffi::aegis_shield_step;\n",
    )?;
    let archive = run(
        "build Rust static archive",
        rustc(scratch).args([
            "--crate-type=staticlib",
            "--extern",
            "aegis_ffi=libaegis_ffi.rlib",
            "--print=native-static-libs",
            "archive.rs",
        ]),
    )?;
    let diagnostics = String::from_utf8_lossy(&archive.stderr);
    let native_libraries = diagnostics
        .lines()
        .find_map(|line| line.strip_prefix("note: native-static-libs:"))
        .ok_or(ProbeError::MissingNativeLibraries)?;
    run(
        "link C caller",
        compiler(scratch)
            .args(["caller.c", "libarchive.a", "-o", "caller"])
            .args(native_libraries.split_whitespace()),
    )?;
    Ok(())
}

const CALLER: &str = r#"
#include "aegis.h"
#include <float.h>
#include <math.h>
#include <stdio.h>
#define CALL(w, i, o) (w), sizeof(ShieldWorkspace), (i), sizeof(ShieldInput), (o), sizeof(double[4])
#define EXPECT(name, code, control, ...) do { \
    AegisStatus status = aegis_shield_step(__VA_ARGS__); \
    if (status != (code)) { \
        fprintf(stderr, "%s: expected status %d, got %d\n", name, (int)(code), (int)status); \
        return 1; \
    } \
    for (size_t channel = 0; channel < 4; ++channel) { \
        if (!(fabs(out[channel] - (control)[channel]) <= (code == 0 ? 1e-9 : 0))) { \
            fprintf(stderr, "%s: output[%zu] expected %.17g, got %.17g\n", \
                    name, channel, (control)[channel], out[channel]); \
            return 1; \
        } \
        out[channel] = sentinel[channel]; \
    } \
    if (guarded[0] != -91 || guarded[5] != 73) { \
        fprintf(stderr, "%s: output guard changed\n", name); \
        return 1; \
    } \
    printf("%d %s\n", (int)status, name); \
} while (0)

int main(void) {
    const ShieldWorkspace workspace = {.h = {{2}, {0, 2}, {0, 0, 2}, {0, 0, 0, 2}}};
    const ShieldInput input = {
        .nominal = {1, 0.5, 0, -0.5}, .lower = {-2, -2, -2, -2}, .upper = {2, 2, 2, 2},
        .braking = {-0.5, 0.25, 0, 0.5}, .phase_one_budget = 32, .iteration_budget = 32
    };
    const double sentinel[4] = {99, 98, 97, 96};
    double guarded[6] = {-91, 99, 98, 97, 96, 73};
    double *out = guarded + 1;
    EXPECT("optimal interior", 0, input.nominal, CALL(&workspace, &input, out));

    ShieldWorkspace constrained = workspace;
    constrained.active_rows = 8;
    constrained.a[0][0] = 1;
    constrained.b[0] = 0.25;
    const double constrained_control[4] = {0.25, 0.5, 0, -0.5};
    ShieldInput limits = input;
    limits.phase_one_budget = 1024;
    limits.iteration_budget = 1024;
    EXPECT("optimal at row and budget limits", 0, constrained_control,
           CALL(&constrained, &limits, out));

    ShieldWorkspace singular = {0};
    EXPECT("fallback on singular Hessian", 1, input.braking, CALL(&singular, &input, out));

    ShieldWorkspace impossible = workspace;
    impossible.active_rows = 1;
    impossible.b[0] = -1;
    EXPECT("infeasible zero row", 3, input.braking, CALL(&impossible, &input, out));

    ShieldInput exhausted = input;
    exhausted.iteration_budget = 0;
    EXPECT("exhausted active-set budget", 4, input.braking, CALL(&workspace, &exhausted, out));
    exhausted = input;
    exhausted.phase_one_budget = 0;
    constrained.b[0] = -0.25;
    EXPECT("exhausted feasible-start budget", 4, input.braking,
           CALL(&constrained, &exhausted, out));

#define REJECT(name, ...) EXPECT(name, 2, sentinel, __VA_ARGS__)
    const size_t wb = sizeof(workspace), ib = sizeof(input), ob = sizeof(sentinel);
    REJECT("null workspace", CALL(NULL, &input, out));
    REJECT("null input", CALL(&workspace, NULL, out));
    REJECT("null output", CALL(&workspace, &input, NULL));
    REJECT("short workspace", &workspace, wb - 1, &input, ib, out, ob);
    REJECT("long input", &workspace, wb, &input, ib + 1, out, ob);
    REJECT("short output", &workspace, wb, &input, ib, out, ob - 1);
    REJECT("misaligned workspace",
           CALL((const ShieldWorkspace *)((uintptr_t)&workspace + 1), &input, out));
    REJECT("misaligned input",
           CALL(&workspace, (const ShieldInput *)((uintptr_t)&input + 1), out));
    REJECT("misaligned output", CALL(&workspace, &input, (double *)((uintptr_t)out + 1)));
    REJECT("workspace address overflow",
           CALL((const ShieldWorkspace *)(UINTPTR_MAX & ~(uintptr_t)7), &input, out));
    REJECT("workspace overlaps input",
           CALL(&workspace, (const ShieldInput *)(uintptr_t)&workspace, out));

    ShieldWorkspace overlapping_workspace = workspace;
    ShieldInput overlapping_input = input;
    REJECT("output overlaps workspace", CALL(&overlapping_workspace, &input, overlapping_workspace.h[0]));
    REJECT("output overlaps input", CALL(&workspace, &overlapping_input, overlapping_input.state));
    for (size_t channel = 0; channel < 4; ++channel) {
        if (overlapping_workspace.h[0][channel] != workspace.h[0][channel]) {
            fputs("output overlaps workspace: workspace changed\n", stderr);
            return 1;
        }
        if (overlapping_input.state[channel] != input.state[channel]) {
            fputs("output overlaps input: input changed\n", stderr);
            return 1;
        }
    }
#define BAD_INPUT(name, field, value) do { \
    ShieldInput invalid = input; \
    invalid.field = (value); \
    REJECT(name, CALL(&workspace, &invalid, out)); \
} while (0)
#define BAD_WORKSPACE(name, field, value) do { \
    ShieldWorkspace invalid = workspace; \
    invalid.field = (value); \
    REJECT(name, CALL(&invalid, &input, out)); \
} while (0)
    BAD_INPUT("nonfinite state", state[3], INFINITY);
    BAD_INPUT("nonfinite nominal", nominal[0], NAN);
    BAD_INPUT("nonfinite lower bound", lower[0], -INFINITY);
    BAD_INPUT("nonfinite upper bound", upper[0], INFINITY);
    BAD_INPUT("nonfinite braking", braking[0], NAN);
    BAD_INPUT("reversed bounds", upper[0], -3);
    BAD_INPUT("braking outside bounds", braking[0], 3);
    BAD_INPUT("oversized feasible-start budget", phase_one_budget, 1025);
    BAD_INPUT("oversized active-set budget", iteration_budget, 1025);
    BAD_INPUT("centered cost overflow", nominal[0], DBL_MAX);
    BAD_WORKSPACE("too many active rows", active_rows, 9);
    BAD_WORKSPACE("nonfinite Hessian", h[3][3], NAN);
    BAD_WORKSPACE("nonfinite linear cost", c[3], INFINITY);
    BAD_WORKSPACE("nonfinite inactive row coefficient", a[15][3], -INFINITY);
    BAD_WORKSPACE("nonfinite inactive row bound", b[15], NAN);
"#;

const EXPECTED_CASES: &[&str] = &[
    "0 optimal interior",
    "0 optimal at row and budget limits",
    "1 fallback on singular Hessian",
    "3 infeasible zero row",
    "4 exhausted active-set budget",
    "4 exhausted feasible-start budget",
    "2 null workspace",
    "2 null input",
    "2 null output",
    "2 short workspace",
    "2 long input",
    "2 short output",
    "2 misaligned workspace",
    "2 misaligned input",
    "2 misaligned output",
    "2 workspace address overflow",
    "2 workspace overlaps input",
    "2 output overlaps workspace",
    "2 output overlaps input",
    "2 nonfinite state",
    "2 nonfinite nominal",
    "2 nonfinite lower bound",
    "2 nonfinite upper bound",
    "2 nonfinite braking",
    "2 reversed bounds",
    "2 braking outside bounds",
    "2 oversized feasible-start budget",
    "2 oversized active-set budget",
    "2 centered cost overflow",
    "2 too many active rows",
    "2 nonfinite Hessian",
    "2 nonfinite linear cost",
    "2 nonfinite inactive row coefficient",
    "2 nonfinite inactive row bound",
];

#[test]
fn c_caller_observes_shield_contract() -> Result<(), ProbeError> {
    let scratch = Scratch::new()?;
    fs::write(
        scratch.0.join("caller.c"),
        [CALLER, "    return 0;\n}\n"].concat(),
    )?;
    compile_rust_libraries(&scratch)?;
    link_caller(&scratch)?;
    let output = run(
        "execute C caller",
        &mut Command::new(scratch.0.join("caller")),
    )?;
    check_coverage(&String::from_utf8_lossy(&output.stdout))
}

fn check_coverage(stdout: &str) -> Result<(), ProbeError> {
    let mut observed = BTreeSet::new();
    for case in stdout.lines() {
        if !EXPECTED_CASES.contains(&case) {
            return Err(ProbeError::UnexpectedCase(case.into()));
        }
        if !observed.insert(case) {
            return Err(ProbeError::DuplicateCase(case.into()));
        }
    }

    let missing: Vec<_> = EXPECTED_CASES
        .iter()
        .copied()
        .filter(|case| !observed.contains(case))
        .collect();
    if !missing.is_empty() {
        return Err(ProbeError::MissingCases(missing));
    }
    Ok(())
}

#[test]
fn coverage_rejects_incomplete_or_incorrect_reports() {
    let omitted = ["4 exhausted feasible-start budget", "2 long input"];
    let incomplete = EXPECTED_CASES
        .iter()
        .copied()
        .filter(|case| !omitted.contains(case))
        .collect::<Vec<_>>()
        .join("\n");
    match check_coverage(&incomplete) {
        Err(ProbeError::MissingCases(cases)) => assert_eq!(cases, omitted),
        other => panic!("expected missing C cases, got {other:?}"),
    }

    let complete = EXPECTED_CASES.join("\n");
    assert!(check_coverage(&complete).is_ok());
    assert!(matches!(
        check_coverage(&format!("{complete}\n0 optimal interior")),
        Err(ProbeError::DuplicateCase(case)) if case == "0 optimal interior"
    ));
    let incorrect = complete.replacen("0 optimal interior", "1 optimal interior", 1);
    assert!(matches!(
        check_coverage(&incorrect),
        Err(ProbeError::UnexpectedCase(case)) if case == "1 optimal interior"
    ));
}
