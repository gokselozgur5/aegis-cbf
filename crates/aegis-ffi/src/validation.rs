use crate::conversion::foreign_slice_extent;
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
    let extent = foreign_slice_extent(bytes as u64, 1, size_of::<T>())?;
    if extent != size_of::<T>() {
        return Err(BufferError::Length);
    }
    if ptr.is_null() {
        return Err(BufferError::Null);
    }
    let start = ptr as usize;
    if !ptr.is_aligned() {
        return Err(BufferError::Alignment);
    }
    let end = start
        .checked_add(extent)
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
