#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Command, Output};

#[derive(Debug)]
enum ProbeError {
    Io(io::Error),
    MissingNativeLibraries,
    Command { stage: &'static str, output: Output },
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
    let output = command.output()?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(ProbeError::Command { stage, output })
    }
}

fn compiler(scratch: &Scratch) -> Command {
    let mut cc = Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()));
    cc.current_dir(&scratch.0)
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
