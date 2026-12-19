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
    /// Required capacity of caller-provided storage in bytes.
    pub const SIZE: usize = core::mem::size_of::<Self>();
    /// Required alignment of caller-provided storage in bytes.
    pub const ALIGN: usize = core::mem::align_of::<Self>();
}
