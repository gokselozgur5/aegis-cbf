//! First loss of a safety margin along sampled trajectory data.

/// First contact of a sampled margin with the unsafe side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Crossing {
    /// The margin is nonnegative at `before` and negative at `after`.
    SignChange { before: f64, after: f64 },
}

/// Failure to evaluate the margin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrossingError {
    /// A sampled or evaluated margin is NaN.
    NanMargin { time: f64 },
}

/// Finds the first negative sample and brackets it with the one before.
///
/// `samples` holds `(time, margin)` pairs in increasing time order.
///
/// Only the first crossing is reported. Several crossings inside one sample
/// interval are not detected.
pub fn first_crossing(
    samples: &[(f64, f64)],
    _margin: impl Fn(f64) -> f64,
    _max_evaluations: usize,
) -> Result<Option<Crossing>, CrossingError> {
    let mut before = None;
    for &(time, value) in samples {
        if value < 0.0 {
            if let Some(before) = before {
                let after = time;
                return Ok(Some(Crossing::SignChange { before, after }));
            }
        }
        before = Some(time);
    }
    Ok(None)
}
