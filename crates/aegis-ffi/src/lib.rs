//! Fixed-layout storage for the embedded shield.
#![no_std]
#![forbid(unsafe_code)]

mod layout;

pub use layout::{ShieldWorkspace, WorkspaceInitError};
