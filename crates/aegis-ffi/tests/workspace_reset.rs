use aegis_ffi::ShieldWorkspace;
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
