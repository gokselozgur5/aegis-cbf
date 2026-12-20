use crate::conversion::foreign_slice_extent;
use crate::validation::{disjoint, range, BufferError};
use crate::{shield, ShieldInput, ShieldStatus, ShieldWorkspace};

/// Selects four controls. All three lengths are exact byte counts.
///
/// Returns a signed 32-bit [`ShieldStatus`] code. Invalid input leaves the
/// output untouched. A successful solve writes the selected control. Other
/// solver outcomes write the configured braking control.
///
/// # Safety
///
/// If the structural checks pass, both input regions must hold initialized
/// values of the indicated types and stay readable and unmodified throughout
/// the call. The output region must be writable and exclusively accessible
/// for the call. The three regions must be disjoint. The caller is responsible
/// for allocation validity and pointer provenance.
#[no_mangle]
pub unsafe extern "C" fn aegis_shield_step(
    workspace: *const ShieldWorkspace,
    workspace_bytes: usize,
    input: *const ShieldInput,
    input_bytes: usize,
    output: *mut f64,
    output_bytes: usize,
) -> i32 {
    let output_extent = foreign_slice_extent(4, core::mem::size_of::<f64>(), output_bytes);
    if output_extent.ok() != Some(output_bytes) {
        return ShieldStatus::InvalidInput as i32;
    }
    let output = output.cast::<[f64; 4]>();
    let buffers = || -> Result<(), BufferError> {
        disjoint([
            range(workspace, workspace_bytes)?,
            range(input, input_bytes)?,
            range(output.cast_const(), output_bytes)?,
        ])
    };
    if buffers().is_err() {
        return ShieldStatus::InvalidInput as i32;
    }
    // SAFETY: Structural checks passed and the caller guarantees both typed reads.
    let result = unsafe { shield::step(&*workspace, &*input) };
    let Ok((status, control)) = result else {
        return ShieldStatus::InvalidInput as i32;
    };
    if status == ShieldStatus::InvalidInput {
        return status as i32;
    }
    // SAFETY: The checked output is disjoint and the caller guarantees exclusive write access.
    unsafe { output.write(control) };
    status as i32
}
