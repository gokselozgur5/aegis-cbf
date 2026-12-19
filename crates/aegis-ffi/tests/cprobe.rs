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
