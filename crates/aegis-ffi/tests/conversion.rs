use aegis_ffi::{
    aegis_shield_step, foreign_slice_extent, ShieldInput, ShieldStatus, ShieldWorkspace,
};
use core::mem::size_of;

const UNCHANGED: [f64; 4] = [99.; 4];

fn blank_input() -> ShieldInput {
    ShieldInput {
        state: [0.; 4],
        nominal: [0.; 4],
        lower: [0.; 4],
        upper: [0.; 4],
        braking: [0.; 4],
        phase_one_budget: 0,
        iteration_budget: 0,
    }
}

#[test]
fn maximum_width_lengths_and_near_limit_products_are_input_errors() {
    let element_bytes = size_of::<f64>();
    let limit = (isize::MAX as usize) / element_bytes;
    let capacity = isize::MAX as usize;
    assert_eq!(
        foreign_slice_extent(limit as u64, element_bytes, capacity),
        Ok(limit * element_bytes)
    );
    assert_eq!(
        foreign_slice_extent(limit as u64 + 1, element_bytes, capacity),
        Err(ShieldStatus::InvalidInput)
    );
    assert_eq!(
        foreign_slice_extent(u64::MAX, element_bytes, capacity),
        Err(ShieldStatus::InvalidInput)
    );
    assert_eq!(
        foreign_slice_extent(usize::MAX as u64, 1, size_of::<ShieldWorkspace>()),
        Err(ShieldStatus::InvalidInput)
    );
}

#[test]
fn overflow_or_capacity_returns_before_pointer_conversion() {
    assert_eq!(
        foreign_slice_extent(17, 1, 16),
        Err(ShieldStatus::InvalidInput)
    );
    let workspace = ShieldWorkspace {
        active_rows: 17,
        ..ShieldWorkspace::default()
    };
    let valid = ShieldWorkspace::default();
    let input = blank_input();
    let mut output = UNCHANGED;
    let wild = usize::MAX & !(ShieldWorkspace::ALIGN - 1);
    // SAFETY: The wild pointer and oversized length must fail before conversion.
    let status = unsafe {
        aegis_shield_step(
            core::ptr::without_provenance(wild),
            usize::MAX,
            &input,
            size_of::<ShieldInput>(),
            output.as_mut_ptr(),
            size_of::<[f64; 4]>(),
        )
    };
    assert_eq!(status, ShieldStatus::InvalidInput as i32);
    assert_eq!(output, UNCHANGED);

    // SAFETY: A length above output capacity must leave the buffer untouched.
    let status = unsafe {
        aegis_shield_step(
            &valid,
            size_of::<ShieldWorkspace>(),
            &input,
            size_of::<ShieldInput>(),
            output.as_mut_ptr(),
            size_of::<[f64; 4]>() + 1,
        )
    };
    assert_eq!(status, ShieldStatus::InvalidInput as i32);
    assert_eq!(output, UNCHANGED);

    // SAFETY: Seventeen rows exceed conversion capacity after the shield guard.
    let status = unsafe {
        aegis_shield_step(
            &workspace,
            size_of::<ShieldWorkspace>(),
            &input,
            size_of::<ShieldInput>(),
            output.as_mut_ptr(),
            size_of::<[f64; 4]>(),
        )
    };
    assert_eq!(status, ShieldStatus::InvalidInput as i32);
    assert_eq!(output, UNCHANGED);
}

#[test]
fn maximum_width_c_lengths_leave_output_untouched() {
    let workspace = ShieldWorkspace::default();
    let input = blank_input();
    let mut output = UNCHANGED;
    let wb = size_of::<ShieldWorkspace>();
    let ib = size_of::<ShieldInput>();
    let ob = size_of::<[f64; 4]>();

    for (workspace_bytes, input_bytes, output_bytes) in [
        (usize::MAX, ib, ob),
        (wb, usize::MAX, ob),
        (wb, ib, usize::MAX),
    ] {
        // SAFETY: Rejected lengths must fail before pointer conversion or writes.
        let status = unsafe {
            aegis_shield_step(
                &workspace,
                workspace_bytes,
                &input,
                input_bytes,
                output.as_mut_ptr(),
                output_bytes,
            )
        };
        assert_eq!(status, ShieldStatus::InvalidInput as i32);
        assert_eq!(output, UNCHANGED);
    }
}
