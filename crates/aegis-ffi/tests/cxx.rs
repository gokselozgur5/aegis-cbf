#![forbid(unsafe_code)]
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = UNIX_EPOCH.elapsed().unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("aegis-cxx-{}-{stamp}", std::process::id()));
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
