#![forbid(unsafe_code)]
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = UNIX_EPOCH.elapsed().unwrap().as_nanos();
        let path = std::env::temp_dir().join(scratch_name(std::process::id(), stamp));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .expect("create C++ scratch directory");
        Self(path)
    }

    fn compiler(&self) -> Command {
        let mut cxx = Command::new(std::env::var_os("CXX").unwrap_or_else(|| "c++".into()));
        cxx.current_dir(&self.0)
            .env("TMPDIR", &self.0)
            .args(["-std=c++11", "-pedantic-errors", "-I"])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        cxx
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch_name(pid: u32, stamp: u128) -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("aegis-cxx-{pid}-{stamp}-{sequence}")
}

#[test]
fn scratch_names_differ_for_the_same_pid_and_timestamp() {
    assert_ne!(scratch_name(7, 42), scratch_name(7, 42));
}

#[test]
fn parallel_scratch_directories_are_distinct() {
    let threads: Vec<_> = (0..32).map(|_| std::thread::spawn(Scratch::new)).collect();
    let scratches: Vec<Scratch> = threads
        .into_iter()
        .map(|thread| thread.join().expect("create scratch in parallel"))
        .collect();
    let paths: std::collections::HashSet<&Path> = scratches
        .iter()
        .map(|scratch| scratch.0.as_path())
        .collect();
    assert_eq!(paths.len(), scratches.len());
}

#[test]
fn public_header_compiles_as_cpp() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("header.cpp"), "#include \"aegis.h\"\n").expect("write header probe");
    let status = scratch
        .compiler()
        .args(["-fsyntax-only", "header.cpp"])
        .status()
        .expect("run C++ compiler");
    assert!(status.success(), "public header failed to compile as C++");
}

const CALLER: &str = r#"
#include "aegis.h"
static_assert(sizeof(ShieldWorkspace) == 808, "workspace ABI size");
static_assert(alignof(ShieldWorkspace) == 8, "workspace ABI alignment");
static_assert(sizeof(ShieldInput) == 168, "input ABI size");
static_assert(alignof(ShieldInput) == 8, "input ABI alignment");

int budget();
int main() {
    double output[] = {11, 22, 33, 44};
    auto status = aegis_shield_step(nullptr, 0, nullptr, 0, output, sizeof output);
    return status != 2 || budget() != 1024 ||
        output[0] != 11 || output[1] != 22 || output[2] != 33 || output[3] != 44;
}
"#;

const CONSTANTS: &str = r#"
#include "aegis.h"
int budget() {
    return AEGIS_SHIELD_MAX_BUDGET;
}
"#;

#[test]
fn public_header_links_in_two_translation_units() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("caller.cpp"), CALLER).expect("write caller translation unit");
    fs::write(scratch.0.join("constants.cpp"), CONSTANTS)
        .expect("write constants translation unit");
    let archive = build_archive(&scratch);
    let stderr = String::from_utf8_lossy(&archive.stderr);
    let libraries = stderr
        .lines()
        .find_map(|line| line.strip_prefix("note: native-static-libs:"))
        .expect("find Rust static library linker flags");
    let status = scratch
        .compiler()
        .args([
            "caller.cpp",
            "constants.cpp",
            "target/debug/libprobe.a",
            "-o",
            "caller",
        ])
        .args(libraries.split_whitespace())
        .status()
        .expect("link C++ translation units");
    assert!(status.success(), "link C++ translation units");
    let status = Command::new(scratch.0.join("caller"))
        .status()
        .expect("run C++ caller");
    assert!(status.success(), "unexpected C++ caller result");
}

fn build_archive(scratch: &Scratch) -> std::process::Output {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let package = format!(
        "[package]\nname = \"probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\
         [lib]\npath = \"archive.rs\"\ncrate-type = [\"staticlib\"]\n\
         [dependencies]\naegis-ffi.path = {manifest:?}\n"
    );
    fs::write(scratch.0.join("Cargo.toml"), package).expect("write archive manifest");
    fs::write(
        scratch.0.join("archive.rs"),
        "pub use aegis_ffi::aegis_shield_step;\n",
    )
    .expect("write archive source");
    let output = Command::new(env!("CARGO"))
        .current_dir(&scratch.0)
        .env("TMPDIR", &scratch.0)
        .env("CARGO_TARGET_DIR", scratch.0.join("target"))
        .args(["rustc", "--offline", "--", "--print=native-static-libs"])
        .output()
        .expect("build Rust archive");
    assert!(
        output.status.success(),
        "archive build failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}
