/// Failure to expand a polynomial from the supplied poles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoleError {
    /// The buffer cannot hold all coefficients, including the leading one.
    InsufficientCapacity,
    /// A pole is NaN or infinite.
    NonFinitePole,
    /// A pole is zero or positive.
    UnstablePole,
    /// An intermediate product or sum is nonfinite.
    NonFiniteCoefficient,
    /// The positive constant term underflowed to zero during expansion.
    ConstantTermUnderflow,
}

///
/// Poles must be finite and strictly negative. Coefficients are written in
/// ascending powers, including the leading 1 (also the empty product).
///
/// Returns the number of coefficients written. The unused tail is preserved
/// on success, and the entire buffer is preserved on error.
pub fn expand_poles<const N: usize>(
    poles: &[f64],
    coefficients: &mut [f64; N],
) -> Result<usize, PoleError> {
    if poles.len() >= N {
        return Err(PoleError::InsufficientCapacity);
    }
    let mut expanded = [0.0; N];
    expanded[0] = 1.0;
    for (degree, &pole) in poles.iter().enumerate() {
        if !pole.is_finite() {
            return Err(PoleError::NonFinitePole);
        }
        if pole >= 0.0 {
            return Err(PoleError::UnstablePole);
        }
        let mut previous = 0.0;
        for entry in &mut expanded[..degree + 2] {
            let coefficient = -pole * *entry + previous;
            if !coefficient.is_finite() {
                return Err(PoleError::NonFiniteCoefficient);
            }
            previous = *entry;
            *entry = coefficient;
        }
    }
    if expanded[0] == 0.0 {
        return Err(PoleError::ConstantTermUnderflow);
    }
    let written = poles.len() + 1;
    coefficients[..written].copy_from_slice(&expanded[..written]);
    Ok(written)
}
