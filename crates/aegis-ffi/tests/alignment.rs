use aegis_ffi::{ShieldWorkspace, WorkspaceInitError};

const SIZE: usize = 808;
const ALIGN: usize = 8;
const CANARY: u8 = 0xa5;
const BUFFER_SIZE: usize = SIZE + 2 * ALIGN;

#[repr(C, align(8))]
struct AlignedBuffer([u8; BUFFER_SIZE]);

#[test]
fn initialization_checks_every_documented_alignment_offset() {
    for offset in ALIGN..2 * ALIGN {
        let mut buffer = AlignedBuffer([CANARY; BUFFER_SIZE]);
        let mut expected = [CANARY; BUFFER_SIZE];
        let result = if offset == ALIGN {
            expected[offset..offset + SIZE].fill(0);
            Ok(())
        } else {
            Err(WorkspaceInitError::Misaligned { required: ALIGN })
        };

        assert_eq!(
            ShieldWorkspace::initialize(&mut buffer.0[offset..offset + SIZE]),
            result,
            "offset {offset}"
        );
        assert_eq!(buffer.0, expected, "offset {offset}");
    }
}

#[test]
fn short_storage_returns_capacity_error_at_every_alignment_offset() {
    for offset in ALIGN..2 * ALIGN {
        let mut buffer = AlignedBuffer([CANARY; BUFFER_SIZE]);
        let provided = SIZE - 1;

        assert_eq!(
            ShieldWorkspace::initialize(&mut buffer.0[offset..offset + provided]),
            Err(WorkspaceInitError::InsufficientCapacity {
                required: SIZE,
                provided,
            }),
            "offset {offset}"
        );
        assert_eq!(buffer.0, [CANARY; BUFFER_SIZE], "offset {offset}");
    }
}
