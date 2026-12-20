use crate::validation::BufferError;

/// Converts a foreign integer length into a byte extent.
///
/// The product `len * element_bytes` uses checked arithmetic. Overflow, a
/// length that does not fit the host, a product above `isize::MAX`, or an
/// extent above `capacity` is an input error. Call this before converting a
/// foreign pointer into a slice.
pub(crate) fn foreign_slice_extent(
    len: u64,
    element_bytes: usize,
    capacity: usize,
) -> Result<usize, BufferError> {
    let count = usize::try_from(len).map_err(|_| BufferError::Length)?;
    let bytes = count
        .checked_mul(element_bytes)
        .ok_or(BufferError::Length)?;
    if bytes > isize::MAX as usize || bytes > capacity {
        return Err(BufferError::Length);
    }
    Ok(bytes)
}
