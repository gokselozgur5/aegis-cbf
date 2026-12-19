use aegis_ffi::{ShieldWorkspace, WorkspaceInitError};
use core::mem::{align_of, offset_of, size_of};

#[repr(C, align(8))]
struct AlignedBuffer([u8; 824]);

#[test]
fn shield_workspace_matches_documented_c_layout() {
    assert_eq!(size_of::<ShieldWorkspace>(), 808);
    assert_eq!(align_of::<ShieldWorkspace>(), 8);
    assert_eq!(ShieldWorkspace::SIZE, 808);
    assert_eq!(ShieldWorkspace::ALIGN, 8);
    assert_eq!(offset_of!(ShieldWorkspace, h), 0);
    assert_eq!(offset_of!(ShieldWorkspace, c), 128);
    assert_eq!(offset_of!(ShieldWorkspace, a), 160);
    assert_eq!(offset_of!(ShieldWorkspace, b), 672);
    assert_eq!(offset_of!(ShieldWorkspace, active_rows), 800);
}

#[test]
fn short_capacity_leaves_workspace_and_guards_untouched() {
    let mut buffer = AlignedBuffer([0xa5; 824]);

    for provided in [0, 807] {
        assert_eq!(
            ShieldWorkspace::initialize(&mut buffer.0[8..8 + provided]),
            Err(WorkspaceInitError::InsufficientCapacity {
                required: 808,
                provided,
            })
        );
        assert_eq!(buffer.0, [0xa5; 824]);
    }
}

#[test]
fn misaligned_storage_is_rejected_without_writes() {
    let mut buffer = AlignedBuffer([0xa5; 824]);

    assert_eq!(
        ShieldWorkspace::initialize(&mut buffer.0[9..817]),
        Err(WorkspaceInitError::Misaligned { required: 8 })
    );
    assert_eq!(buffer.0, [0xa5; 824]);
}

#[test]
fn initialization_zeroes_only_the_workspace() {
    for end in [816, 824] {
        let mut buffer = AlignedBuffer([0xa5; 824]);

        assert_eq!(ShieldWorkspace::initialize(&mut buffer.0[8..end]), Ok(()));
        assert_eq!(buffer.0[..8], [0xa5; 8]);
        assert_eq!(buffer.0[8..816], [0; 808]);
        assert_eq!(buffer.0[816..], [0xa5; 8]);
    }
}
