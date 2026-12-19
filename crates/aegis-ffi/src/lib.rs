//! Fixed-layout storage for the embedded shield and its C status codes.
#![no_std]
#![forbid(unsafe_code)]

mod input;
mod layout;
mod shield;
mod status;
mod validation;

pub use input::ShieldInput;
pub use layout::{ShieldWorkspace, WorkspaceInitError};
pub use status::{ShieldStatus, UnknownStatusCode};
