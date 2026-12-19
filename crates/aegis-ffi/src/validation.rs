use core::mem::size_of;
use core::ops::Range;

#[derive(Debug)]
pub(crate) enum BufferError {
    Null,
    Length,
    Alignment,
    AddressOverflow,
    Overlap,
}

pub(crate) fn range<T>(ptr: *const T, bytes: usize) -> Result<Range<usize>, BufferError> {
    if ptr.is_null() {
        return Err(BufferError::Null);
    }
    if bytes != size_of::<T>() || bytes > isize::MAX as usize {
        return Err(BufferError::Length);
    }
    let start = ptr as usize;
    if !ptr.is_aligned() {
        return Err(BufferError::Alignment);
    }
    let end = start
        .checked_add(bytes)
        .ok_or(BufferError::AddressOverflow)?;
    Ok(start..end)
}

pub(crate) fn disjoint(ranges: [Range<usize>; 3]) -> Result<(), BufferError> {
    for (index, range) in ranges.iter().enumerate() {
        for other in &ranges[..index] {
            if range.start < other.end && other.start < range.end {
                return Err(BufferError::Overlap);
            }
        }
    }
    Ok(())
}
