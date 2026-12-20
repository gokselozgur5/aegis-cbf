use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldStatus, ShieldWorkspace};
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
    let workspace = ShieldWorkspace::default();
    let input = blank_input();
    let mut output = UNCHANGED;
    let wb = size_of::<ShieldWorkspace>();
    let ib = size_of::<ShieldInput>();
    let ob = size_of::<[f64; 4]>();
    let near_limit = (isize::MAX as usize / size_of::<f64>()) * size_of::<f64>();
    let overflow_bytes = (isize::MAX as usize / size_of::<f64>() + 1).saturating_mul(8);

    for (workspace_bytes, input_bytes, output_bytes) in [
        (usize::MAX, ib, ob),
        (wb, usize::MAX, ob),
        (wb, ib, usize::MAX),
        (wb, ib, near_limit),
        (wb, ib, overflow_bytes),
        (u64::MAX as usize, ib, ob),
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

#[test]
fn overflow_or_capacity_returns_before_pointer_conversion() {
    let workspace = ShieldWorkspace {
        active_rows: u64::MAX,
        ..ShieldWorkspace::default()
    };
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
            &workspace,
            size_of::<ShieldWorkspace>(),
            &input,
            size_of::<ShieldInput>(),
            output.as_mut_ptr(),
            size_of::<[f64; 4]>() + 1,
        )
    };
    assert_eq!(status, ShieldStatus::InvalidInput as i32);
    assert_eq!(output, UNCHANGED);

    // SAFETY: A maximum-width row count must fail without writing output.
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
