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

/// Finds the first negative sample and bisects the interval that precedes it.
///
/// `samples` holds `(time, margin)` pairs in increasing time order.
/// `margin` is called at most `max_evaluations` times, inside that interval.
///
/// Only the first crossing is reported. Several crossings inside one sample
/// interval are not detected.
pub fn first_crossing(
    samples: &[(f64, f64)],
    margin: impl Fn(f64) -> f64,
    max_evaluations: usize,
) -> Result<Option<Crossing>, CrossingError> {
    let mut before = None;
    for &(time, value) in samples {
        if value < 0.0 {
            if let Some(before) = before {
                return bisect(before, time, margin, max_evaluations).map(Some);
            }
        }
        before = Some(time);
    }
    Ok(None)
}

fn bisect(
    mut before: f64,
    mut after: f64,
    margin: impl Fn(f64) -> f64,
    max_evaluations: usize,
) -> Result<Crossing, CrossingError> {
    for _ in 0..max_evaluations {
        let time = 0.5 * before + 0.5 * after;
        // No representable time remains strictly inside the bracket.
        if time <= before || time >= after {
            break;
        }
        let value = margin(time);
        if value < 0.0 {
            after = time;
        } else {
            before = time;
        }
    }
    Ok(Crossing::SignChange { before, after })
}
