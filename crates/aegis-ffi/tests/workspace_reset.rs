use aegis_ffi::{aegis_shield_step, ShieldInput, ShieldStatus, ShieldWorkspace};
use std::mem::size_of_val;

const CANARY: [u8; 32] = [0xa5; 32];

/// One allocation holding a workspace and the bytes that directly follow it.
#[repr(C)]
struct Arena {
    workspace: ShieldWorkspace,
    canary: [u8; 32],
}

fn workspace_bytes(workspace: &ShieldWorkspace) -> &[u8] {
    // SAFETY: The layout has no padding, so all SIZE bytes are initialized,
    // and the returned slice borrows the workspace.
    unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(workspace).cast(),
            size_of_val(workspace),
        )
    }
}

#[test]
fn reset_zeroes_exactly_the_workspace() {
    let mut arena = Arena {
        workspace: ShieldWorkspace {
            h: [[1.0; 4]; 4],
            c: [-0.0; 4],
            a: [[f64::NAN; 4]; 16],
            b: [f64::INFINITY; 16],
            active_rows: u64::MAX,
        },
        canary: CANARY,
    };
    arena.workspace.reset();
    assert_eq!(workspace_bytes(&arena.workspace), [0; 808]);
    assert_eq!(arena.canary, CANARY);
}

fn step(workspace: &ShieldWorkspace) -> (i32, [f64; 4]) {
    let input = ShieldInput {
        state: [0.0; 4],
        nominal: [1.0, 0.5, 0.0, -0.5],
        lower: [-2.0; 4],
        upper: [2.0; 4],
        braking: [0.0; 4],
        phase_one_budget: 64,
        iteration_budget: 64,
    };
    let mut output = [99.0; 4];
    // SAFETY: The references supply disjoint, aligned regions of the exact sizes.
    let status = unsafe {
        aegis_shield_step(
            workspace,
            size_of_val(workspace),
            &input,
            size_of_val(&input),
            output.as_mut_ptr(),
            size_of_val(&output),
        )
    };
    (status, output)
}

/// Writes only the Hessian diagonal and one row, relying on zeros elsewhere.
fn write_case_b(workspace: &mut ShieldWorkspace) {
    for (axis, row) in workspace.h.iter_mut().enumerate() {
        row[axis] = 2.0;
    }
    workspace.a[0][0] = 1.0;
    workspace.b[0] = 0.25;
    workspace.active_rows = 1;
}

#[test]
fn fresh_workspace_solves_the_sparse_case() {
    let mut fresh = ShieldWorkspace::default();
    write_case_b(&mut fresh);
    let optimal = ShieldStatus::Optimal as i32;
    assert_eq!(step(&fresh), (optimal, [0.25, 0.5, 0.0, -0.5]));
}

/// Fills every coefficient group that the sparse case leaves unwritten.
fn write_case_a(workspace: &mut ShieldWorkspace) {
    workspace.h = [[0.5; 4]; 4];
    for (axis, row) in workspace.h.iter_mut().enumerate() {
        row[axis] = 4.0;
    }
    workspace.c = [-1.0; 4];
    workspace.a[0] = [1.0; 4];
    workspace.a[1][1] = 1.0;
    workspace.b[1] = 0.1;
    workspace.active_rows = 2;
}

#[test]
fn reused_workspace_matches_a_fresh_one_after_reset() {
    let mut fresh = ShieldWorkspace::default();
    write_case_b(&mut fresh);
    let expected = step(&fresh);

    let mut reused = ShieldWorkspace::default();
    write_case_a(&mut reused);
    assert_eq!(step(&reused).0, ShieldStatus::Optimal as i32);
    write_case_b(&mut reused);
    assert_ne!(step(&reused), expected, "stale coefficients must matter");

    reused.reset();
    write_case_b(&mut reused);
    assert_eq!(step(&reused), expected);
}
