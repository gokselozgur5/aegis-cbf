//! Checked C interface, workspace storage, and status codes for the embedded shield.
#![no_std]
#![deny(unsafe_code, unsafe_op_in_unsafe_fn)]

#[allow(unsafe_code)]
mod entry;

mod conversion;
mod input;
mod layout;
mod shield;
mod status;
mod validation;

pub use entry::aegis_shield_step;
pub use input::ShieldInput;
pub use layout::{ShieldWorkspace, WorkspaceInitError};
pub use status::{ShieldStatus, UnknownStatusCode};
