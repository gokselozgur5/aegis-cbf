/// Why warm-start multipliers could not be remapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemapError {
    /// Prior identities and prior multipliers differ in length.
    LengthMismatch,
    /// An identity list is longer than the capacity `M`.
    CapacityExceeded,
    /// One list names the same constraint twice.
    DuplicateIdentity { identity: u32 },
}

/// Moves each prior multiplier to the next row with the same constraint identity.
///
/// Entry `i` belongs to `next_identities[i]`. New identities and entries past
/// the next list are zero. Prior identities absent from the next list are dropped.
/// Multiplier values are copied without numerical validation.
pub fn remap_multipliers<const M: usize>(
    prior_identities: &[u32],
    prior_multipliers: &[f64],
    next_identities: &[u32],
) -> Result<[f64; M], RemapError> {
    if prior_identities.len() != prior_multipliers.len() {
        return Err(RemapError::LengthMismatch);
    }
    let count = prior_identities.len().max(next_identities.len());
    if count > M {
        return Err(RemapError::CapacityExceeded);
    }
    let mut mapped = [0.0; M];
    for first in 0..count {
        for second in 0..count {
            for list in [prior_identities, next_identities] {
                match list.get(second) {
                    Some(&identity) if first < second && list[first] == identity => {
                        return Err(RemapError::DuplicateIdentity { identity });
                    }
                    _ => {}
                }
            }
            let next = next_identities.get(first);
            let matched = next.is_some() && next == prior_identities.get(second);
            if let (true, Some(&value)) = (matched, prior_multipliers.get(second)) {
                mapped[first] = value;
            }
        }
    }
    Ok(mapped)
}
