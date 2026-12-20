//! Run a C consumer compiled against the frozen public header.
#![forbid(unsafe_code)]
#![cfg(unix)]

use std::fmt;
use std::io;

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

#[test]
fn consumer_errors_preserve_the_failing_stage() {
    let error = ConsumerError::Launch {
        stage: "compile frozen consumer",
        error: io::Error::from(io::ErrorKind::NotFound),
    };
    let text = format!("{error:?}");
    assert!(text.contains("compile frozen consumer"));
}
