use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldWorkspace};
use core::mem::size_of;

fn fixture() -> (ShieldWorkspace, ShieldInput) {
    let mut workspace = ShieldWorkspace::default();
    workspace.h[0][0] = 2.;
    workspace.h[1][1] = 2.;
    workspace.h[2][2] = 2.;
    workspace.h[3][3] = 2.;
    workspace.a[0][0] = 1.;
    workspace.b[0] = 0.25;
    workspace.active_rows = 1;
    (
        workspace,
        ShieldInput {
            state: [1., 2., 3., 4.],
            nominal: [1., 0.5, 0., -0.5],
            lower: [-2.; 4],
            upper: [2.; 4],
            braking: [0.; 4],
            phase_one_budget: 32,
            iteration_budget: 32,
        },
    )
}

#[repr(C, align(8))]
struct Arena([u8; 1008]);

fn first_mismatch(before: &[u8; 1008], after: &[u8; 1008]) -> Option<usize> {
    before
        .iter()
        .zip(after)
        .position(|(left, right)| left != right)
}

#[test]
fn overlapping_input_and_output_are_rejected() {
    let (workspace, input) = fixture();
    let mut arena = Arena([0xa5; 1008]);
    let input_at = size_of::<ShieldWorkspace>();
    let output_at = input_at + size_of::<ShieldInput>() - 8;
    let setup = arena.0.as_mut_ptr();
    unsafe {
        core::ptr::write(setup.cast(), workspace);
        core::ptr::write(setup.add(output_at).cast(), [99.; 4]);
        core::ptr::write(setup.add(input_at).cast(), input);
    }
    let before = arena.0;
    let base = arena.0.as_mut_ptr();
    let status = unsafe {
        aegis_shield_step(
            base.cast(),
            size_of::<ShieldWorkspace>(),
            base.add(input_at).cast(),
            size_of::<ShieldInput>(),
            base.add(output_at).cast(),
            32,
        )
    };
    assert_eq!(status, 2, "input@{input_at} output@{output_at}");
    let mutated = first_mismatch(&before, &arena.0);
    assert_eq!(arena.0, before, "overlap 8 mutated byte {mutated:?}");
}

#[test]
fn overlapping_workspace_and_input_are_rejected() {
    let (workspace, input) = fixture();
    let mut arena = Arena([0xa5; 1008]);
    let input_at = size_of::<ShieldWorkspace>() - 8;
    let output_at = input_at + size_of::<ShieldInput>();
    let setup = arena.0.as_mut_ptr();
    unsafe {
        core::ptr::write(setup.add(input_at).cast(), input);
        core::ptr::write(setup.cast(), workspace);
        core::ptr::write(setup.add(output_at).cast(), [99.; 4]);
    }
    let before = arena.0;
    let base = arena.0.as_mut_ptr();
    let status = unsafe {
        aegis_shield_step(
            base.cast(),
            size_of::<ShieldWorkspace>(),
            base.add(input_at).cast(),
            size_of::<ShieldInput>(),
            base.add(output_at).cast(),
            32,
        )
    };
    assert_eq!(status, 2, "workspace@0 input@{input_at}");
    let mutated = first_mismatch(&before, &arena.0);
    assert_eq!(arena.0, before, "overlap 8 mutated byte {mutated:?}");
}

#[test]
fn overlapping_workspace_and_output_are_rejected() {
    let (workspace, input) = fixture();
    let mut arena = Arena([0xa5; 1008]);
    let output_at = size_of::<ShieldWorkspace>() - 8;
    let input_at = output_at + 32;
    let setup = arena.0.as_mut_ptr();
    unsafe {
        core::ptr::write(setup.add(output_at).cast(), [99.; 4]);
        core::ptr::write(setup.cast(), workspace);
        core::ptr::write(setup.add(input_at).cast(), input);
    }
    let before = arena.0;
    let base = arena.0.as_mut_ptr();
    let status = unsafe {
        aegis_shield_step(
            base.cast(),
            size_of::<ShieldWorkspace>(),
            base.add(input_at).cast(),
            size_of::<ShieldInput>(),
            base.add(output_at).cast(),
            32,
        )
    };
    assert_eq!(status, 2, "workspace@0 output@{output_at}");
    let mutated = first_mismatch(&before, &arena.0);
    assert_eq!(arena.0, before, "overlap 8 mutated byte {mutated:?}");
}

#[test]
fn adjacent_disjoint_slices_are_allowed() {
    let (workspace, input) = fixture();
    let mut arena = Arena([0xa5; 1008]);
    let input_at = size_of::<ShieldWorkspace>();
    let output_at = input_at + size_of::<ShieldInput>();
    let base = arena.0.as_mut_ptr();
    unsafe {
        core::ptr::write(base.cast(), workspace);
        core::ptr::write(base.add(input_at).cast(), input);
        core::ptr::write(base.add(output_at).cast(), [99.; 4]);
    }
    let status = unsafe {
        aegis_shield_step(
            base.cast(),
            size_of::<ShieldWorkspace>(),
            base.add(input_at).cast(),
            size_of::<ShieldInput>(),
            base.add(output_at).cast(),
            32,
        )
    };
    let mut output = [0.; 4];
    unsafe {
        core::ptr::copy_nonoverlapping(
            base.add(output_at),
            output.as_mut_ptr().cast(),
            32,
        );
    }
    assert_eq!(status, 0, "adjacent input@{input_at} output@{output_at}");
    assert_eq!(output, [0.25, 0.5, 0.0, -0.5]);
}
