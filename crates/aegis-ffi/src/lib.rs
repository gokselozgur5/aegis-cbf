//! Checked C interface, workspace storage, and status codes for the embedded shield.
#![no_std]
#![deny(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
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

/// Converts a foreign integer length into a byte extent.
///
/// Overflow, a length above the host address limit, or an extent above
/// `capacity` returns [`ShieldStatus::InvalidInput`].
pub fn foreign_slice_extent(
    len: u64,
    element_bytes: usize,
    capacity: usize,
) -> Result<usize, ShieldStatus> {
    conversion::foreign_slice_extent(len, element_bytes, capacity)
        .map_err(|_| ShieldStatus::InvalidInput)
}
