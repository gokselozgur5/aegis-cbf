//! Run a C consumer compiled against the frozen public header.
#![forbid(unsafe_code)]
#![cfg(unix)]

use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Command, Output};

enum ConsumerError {
    Io(io::Error),
    MissingNativeLibraries,
    Launch {
        stage: &'static str,
        error: io::Error,
    },
    Command {
        stage: &'static str,
        output: Output,
    },
}

impl fmt::Debug for ConsumerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "consumer filesystem operation failed: {error}"),
            Self::MissingNativeLibraries => {
                formatter.write_str("rustc did not report its native static link flags")
            }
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

impl From<io::Error> for ConsumerError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> io::Result<Self> {
        let root = std::env::temp_dir();
        for attempt in 0..128 {
            let path = root.join(format!(
                "aegis-ffi-consumer-{}-{attempt}",
                std::process::id()
            ));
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

fn run(stage: &'static str, command: &mut Command) -> Result<Output, ConsumerError> {
    let output = command
        .output()
        .map_err(|error| ConsumerError::Launch { stage, error })?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(ConsumerError::Command { stage, output })
    }
}

fn compiler(scratch: &Scratch) -> Command {
    let mut cc = Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()));
    cc.current_dir(&scratch.0).env("TMPDIR", &scratch.0).args([
        "-std=c11",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-pedantic",
    ]);
    cc
}

const FROZEN_HEADER: &str = r#"#ifndef AEGIS_H
#define AEGIS_H
#include <stddef.h>
#include <stdint.h>
typedef int32_t AegisStatus;
#define AEGIS_STATUS_OPTIMAL INT32_C(0)
#define AEGIS_STATUS_FALLBACK INT32_C(1)
#define AEGIS_STATUS_INVALID_INPUT INT32_C(2)
#define AEGIS_STATUS_INFEASIBLE INT32_C(3)
#define AEGIS_STATUS_EXHAUSTED INT32_C(4)
typedef struct ShieldWorkspace {
    _Alignas(8) double h[4][4];
    double c[4];
    double a[16][4];
    double b[16];
    uint64_t active_rows;
} ShieldWorkspace;
_Static_assert(sizeof(ShieldWorkspace) == 808, "ShieldWorkspace size");
_Static_assert(_Alignof(ShieldWorkspace) == 8, "ShieldWorkspace alignment");
typedef struct ShieldInput {
    _Alignas(8) double state[4];
    double nominal[4];
    double lower[4];
    double upper[4];
    double braking[4];
    uint32_t phase_one_budget;
    uint32_t iteration_budget;
} ShieldInput;
_Static_assert(sizeof(ShieldInput) == 168, "ShieldInput size");
_Static_assert(_Alignof(ShieldInput) == 8, "ShieldInput alignment");
#define AEGIS_SHIELD_MAX_BUDGET UINT32_C(1024)
AegisStatus aegis_shield_step(const ShieldWorkspace *workspace, size_t workspace_bytes,
                             const ShieldInput *input, size_t input_bytes,
                             double *output, size_t output_bytes);
#endif /* AEGIS_H */
"#;

fn write_frozen_header(scratch: &Scratch) -> io::Result<PathBuf> {
    let frozen = scratch.0.join("frozen");
    fs::DirBuilder::new().mode(0o700).create(&frozen)?;
    fs::write(frozen.join("aegis.h"), FROZEN_HEADER)?;
    Ok(frozen)
}

fn rustc(scratch: &Scratch) -> Command {
    let mut rustc = Command::new(option_env!("RUSTC").unwrap_or("rustc"));
    rustc
        .current_dir(&scratch.0)
        .args(["--edition=2021", "-L", "dependency=."])
        .env("TMPDIR", &scratch.0);
    rustc
}

fn compile_candidate_libraries(scratch: &Scratch) -> Result<(), ConsumerError> {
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

fn link_frozen_consumer(scratch: &Scratch, frozen: &PathBuf) -> Result<(), ConsumerError> {
    fs::write(
        scratch.0.join("archive.rs"),
        "pub use aegis_ffi::aegis_shield_step;\n",
    )?;
    let archive = run(
        "build candidate static archive",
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
        .ok_or(ConsumerError::MissingNativeLibraries)?;
    run(
        "link frozen consumer object",
        compiler(scratch)
            .arg("-I")
            .arg(frozen)
            .args(["consumer.o", "libarchive.a", "-o", "consumer"])
            .args(native_libraries.split_whitespace()),
    )?;
    Ok(())
}

const CONSUMER: &str = r#"
#include "aegis.h"
#include <stdio.h>

int main(void) {
    printf("size workspace %zu\nsize input %zu\nsize output %zu\n",
           sizeof(ShieldWorkspace), sizeof(ShieldInput), (size_t)4 * sizeof(double));
    const ShieldWorkspace workspace = {.h = {{2}, {0, 2}, {0, 0, 2}, {0, 0, 0, 2}}};
    const ShieldInput input = {
        .nominal = {1, 0.5, 0, -0.5}, .lower = {-2, -2, -2, -2}, .upper = {2, 2, 2, 2},
        .braking = {-0.5, 0.25, 0, 0.5}, .phase_one_budget = 32, .iteration_budget = 32
    };
    double out[4] = {99, 98, 97, 96};
    AegisStatus status = aegis_shield_step(
        &workspace, sizeof workspace, &input, sizeof input, out, sizeof out);
    if (status != AEGIS_STATUS_OPTIMAL) {
        fprintf(stderr, "optimal: first mismatch status %d\n", (int)status);
        return 1;
    }
    printf("%d optimal\n", (int)status);
    const ShieldWorkspace singular = {0};
    status = aegis_shield_step(&singular, sizeof singular, &input, sizeof input, out, sizeof out);
    if (status != AEGIS_STATUS_FALLBACK) {
        fprintf(stderr, "fallback: first mismatch status %d\n", (int)status);
        return 1;
    }
    printf("%d fallback\n", (int)status);
    double saved[4] = {out[0], out[1], out[2], out[3]};
    status = aegis_shield_step(&workspace, sizeof workspace - 1, &input, sizeof input, out, sizeof out);
    if (status != AEGIS_STATUS_INVALID_INPUT || out[0] != saved[0] || out[1] != saved[1] ||
        out[2] != saved[2] || out[3] != saved[3]) {
        fprintf(stderr, "short workspace: first mismatch status %d\n", (int)status);
        return 1;
    }
    printf("%d invalid\n", (int)status);
    ShieldWorkspace impossible = workspace;
    impossible.active_rows = 1;
    impossible.b[0] = -1;
    status = aegis_shield_step(&impossible, sizeof impossible, &input, sizeof input, out, sizeof out);
    if (status != AEGIS_STATUS_INFEASIBLE) {
        fprintf(stderr, "infeasible: first mismatch status %d\n", (int)status);
        return 1;
    }
    printf("%d infeasible\n", (int)status);
    ShieldInput exhausted = input;
    exhausted.iteration_budget = 0;
    status = aegis_shield_step(&workspace, sizeof workspace, &exhausted, sizeof exhausted, out, sizeof out);
    if (status != AEGIS_STATUS_EXHAUSTED) {
        fprintf(stderr, "exhausted: first mismatch status %d\n", (int)status);
        return 1;
    }
    printf("%d exhausted\n", (int)status);
    return 0;
}
"#;

fn compile_frozen_object(scratch: &Scratch, frozen: &PathBuf) -> Result<(), ConsumerError> {
    fs::write(scratch.0.join("consumer.c"), CONSUMER)?;
    run(
        "compile frozen consumer object",
        compiler(scratch)
            .arg("-I")
            .arg(frozen)
            .args(["-c", "consumer.c", "-o", "consumer.o"]),
    )?;
    Ok(())
}

const EXPECTED_REPORT: &str = "\
size workspace 808
size input 168
size output 32
0 optimal
1 fallback
2 invalid
3 infeasible
4 exhausted
";

fn run_frozen_consumer() -> Result<String, ConsumerError> {
    let scratch = Scratch::new()?;
    let frozen = write_frozen_header(&scratch)?;
    compile_frozen_object(&scratch, &frozen)?;
    compile_candidate_libraries(&scratch)?;
    link_frozen_consumer(&scratch, &frozen)?;
    let output = run(
        "execute previously compiled consumer",
        &mut Command::new(scratch.0.join("consumer")),
    )?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn consumer_errors_preserve_the_failing_stage() {
    let error = ConsumerError::Launch {
        stage: "compile frozen consumer",
        error: io::Error::from(io::ErrorKind::NotFound),
    };
    let text = format!("{error:?}");
    assert!(text.contains("compile frozen consumer"));
}

#[test]
fn private_scratch_directory_is_created() {
    let scratch = Scratch::new().expect("create consumer scratch directory");
    assert!(scratch.0.is_dir());
}

#[test]
fn host_compiler_builds_a_c11_translation_unit() -> Result<(), ConsumerError> {
    let scratch = Scratch::new()?;
    write_frozen_header(&scratch)?;
    fs::write(scratch.0.join("empty.c"), "int main(void) { return 0; }\n")?;
    run(
        "compile empty C unit",
        compiler(&scratch).args(["empty.c", "-o", "empty"]),
    )?;
    run(
        "execute empty C unit",
        &mut Command::new(scratch.0.join("empty")),
    )?;
    Ok(())
}

#[test]
fn frozen_header_compiles_an_independent_consumer_object() -> Result<(), ConsumerError> {
    let scratch = Scratch::new()?;
    let frozen = write_frozen_header(&scratch)?;
    compile_frozen_object(&scratch, &frozen)?;
    assert!(scratch.0.join("consumer.o").is_file());
    compile_candidate_libraries(&scratch)?;
    link_frozen_consumer(&scratch, &frozen)?;
    run(
        "execute previously compiled consumer",
        &mut Command::new(scratch.0.join("consumer")),
    )?;
    Ok(())
}

#[test]
fn previously_compiled_consumer_runs_against_candidate_library() -> Result<(), ConsumerError> {
    run_frozen_consumer()?;
    Ok(())
}

#[test]
fn frozen_consumer_checks_status_and_workspace_sizes() -> Result<(), ConsumerError> {
    let report = run_frozen_consumer()?;
    assert_eq!(report, EXPECTED_REPORT);
    Ok(())
}

#[test]
fn recompiling_against_a_changed_header_reports_a_different_workspace_size(
) -> Result<(), ConsumerError> {
    let scratch = Scratch::new()?;
    let frozen = write_frozen_header(&scratch)?;
    let mutated = FROZEN_HEADER
        .replace(
            "_Static_assert(sizeof(ShieldWorkspace) == 808, \"ShieldWorkspace size\");",
            "",
        )
        .replace(
            "    uint64_t active_rows;\n} ShieldWorkspace;",
            "    uint64_t active_rows;\n    uint64_t pad;\n} ShieldWorkspace;",
        );
    fs::write(scratch.0.join("changed.h"), mutated)?;
    fs::write(
        scratch.0.join("probe.c"),
        "#include \"changed.h\"\n#include <stdio.h>\nint main(void) { printf(\"%zu\\n\", sizeof(ShieldWorkspace)); return 0; }\n",
    )?;
    run(
        "compile recompiled size probe",
        compiler(&scratch).args(["probe.c", "-o", "probe"]),
    )?;
    let probe = run(
        "execute recompiled size probe",
        &mut Command::new(scratch.0.join("probe")),
    )?;
    assert_ne!(String::from_utf8_lossy(&probe.stdout).trim(), "808");
    compile_frozen_object(&scratch, &frozen)?;
    compile_candidate_libraries(&scratch)?;
    link_frozen_consumer(&scratch, &frozen)?;
    let output = run(
        "execute previously compiled consumer",
        &mut Command::new(scratch.0.join("consumer")),
    )?;
    assert_eq!(String::from_utf8_lossy(&output.stdout), EXPECTED_REPORT);
    Ok(())
}

#[test]
fn candidate_libraries_compile_from_current_sources() -> Result<(), ConsumerError> {
    let scratch = Scratch::new()?;
    compile_candidate_libraries(&scratch)?;
    assert!(scratch.0.join("libaegis_ffi.rlib").is_file());
    Ok(())
}
