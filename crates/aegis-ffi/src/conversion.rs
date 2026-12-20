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

#[cfg(test)]
mod tests {
    use super::foreign_slice_extent;
    use crate::validation::BufferError;

    #[test]
    fn rejects_products_past_the_host_address_limit() {
        let element_bytes = 8;
        let limit = (isize::MAX as usize) / element_bytes;
        let capacity = isize::MAX as usize;
        assert!(matches!(
            foreign_slice_extent(limit as u64, element_bytes, capacity),
            Ok(bytes) if bytes == limit * element_bytes
        ));
        assert!(matches!(
            foreign_slice_extent(limit as u64 + 1, element_bytes, capacity),
            Err(BufferError::Length)
        ));
        assert!(matches!(
            foreign_slice_extent(u64::MAX, element_bytes, capacity),
            Err(BufferError::Length)
        ));
    }
}
