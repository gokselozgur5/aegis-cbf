use aegis_linalg::{AegisError, Mat};
use aegis_qp::QpProblem;

/// Coefficient storage for a four-variable QP with up to sixteen inequalities.
///
/// The C layout is 808 bytes with 8-byte alignment and no padding on targets
/// with 4- or 8-byte natural alignment for binary64. It contains no pointers
/// or pointer-sized fields. Coefficients use native byte order in row-major
/// order. Zero initialization leaves an empty problem with a zero Hessian.
#[derive(Default)]
#[repr(C, align(8))]
pub struct ShieldWorkspace {
    /// Symmetric positive-definite Hessian at solve time. Byte offset 0.
    pub h: [[f64; 4]; 4],
    /// Linear objective coefficients. Byte offset 128.
    pub c: [f64; 4],
    /// Inequality coefficients. Byte offset 160.
    pub a: [[f64; 4]; 16],
    /// Inequality upper bounds. Byte offset 672.
    pub b: [f64; 16],
    /// Number of populated inequality rows. Byte offset 800.
    pub active_rows: u64,
}

impl ShieldWorkspace {
    /// Maximum caller-supplied rows accepted by the shield, excluding actuator bounds.
    pub const MAX_ROWS: usize = 8;

    /// Required capacity of caller-provided storage in bytes.
    pub const SIZE: usize = core::mem::size_of::<Self>();
    /// Required alignment of caller-provided storage in bytes.
    pub const ALIGN: usize = core::mem::align_of::<Self>();
}

/// Failure to initialize caller-provided workspace storage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceInitError {
    InsufficientCapacity { required: usize, provided: usize },
    Misaligned { required: usize },
}

impl ShieldWorkspace {
    /// Returns the workspace to the state left by [`Self::initialize`].
    ///
    /// Call it before writing an independent case into reused storage. All
    /// [`Self::SIZE`] bytes become zero and nothing outside them is written.
    ///
    /// The workspace holds only the coefficients `h`, `c`, `a`, `b` and
    /// `active_rows`. Each step builds its filter anew, so no multipliers,
    /// diagnostics or input history persist between calls.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Zeroes exactly one workspace at the start of an initialized byte slice.
    ///
    /// Capacity is checked before alignment. On error, the slice is unchanged.
    /// Any bytes following the workspace retain their original values.
    pub fn initialize(storage: &mut [u8]) -> Result<(), WorkspaceInitError> {
        let provided = storage.len();
        let workspace =
            storage
                .get_mut(..Self::SIZE)
                .ok_or(WorkspaceInitError::InsufficientCapacity {
                    required: Self::SIZE,
                    provided,
                })?;
        if workspace.as_ptr().align_offset(Self::ALIGN) != 0 {
            return Err(WorkspaceInitError::Misaligned {
                required: Self::ALIGN,
            });
        }
        workspace.fill(0);
        Ok(())
    }
}

impl TryFrom<&ShieldWorkspace> for QpProblem<4, 16> {
    type Error = AegisError;

    /// Copies the coefficients and checks row capacity and coefficient finiteness.
    /// Positive definiteness and feasibility are checked by the solver.
    fn try_from(workspace: &ShieldWorkspace) -> Result<Self, Self::Error> {
        crate::conversion::foreign_slice_extent(workspace.active_rows, 1, 16)
            .map_err(|_| AegisError::ActiveRowCapacityExceeded)?;
        let active_rows = usize::try_from(workspace.active_rows)
            .map_err(|_| AegisError::ActiveRowCapacityExceeded)?;
        let problem = Self {
            h: Mat { data: workspace.h },
            c: Mat {
                data: workspace.c.map(|value| [value]),
            },
            a: Mat { data: workspace.a },
            b: Mat {
                data: workspace.b.map(|value| [value]),
            },
            active_rows,
        };
        problem.validate()?;
        Ok(problem)
    }
}
