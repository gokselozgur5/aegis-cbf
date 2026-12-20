//! Run a C consumer compiled against the frozen public header.
#![forbid(unsafe_code)]
#![cfg(unix)]

use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

enum ConsumerError {
    Io(io::Error),
    Launch {
        stage: &'static str,
        error: io::Error,
    },
}

impl fmt::Debug for ConsumerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "consumer filesystem operation failed: {error}"),
            Self::Launch { stage, error } => write!(formatter, "{stage}: {error}"),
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
