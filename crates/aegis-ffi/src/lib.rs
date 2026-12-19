//! Fixed-layout storage for the embedded shield and its C status codes.
#![no_std]
#![forbid(unsafe_code)]

mod layout;
mod status;

pub use layout::{ShieldWorkspace, WorkspaceInitError};
pub use status::{ShieldStatus, UnknownStatusCode};
