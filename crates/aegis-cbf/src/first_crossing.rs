//! First loss of a safety margin along sampled trajectory data.

/// First contact of a sampled margin with the unsafe side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Crossing {
    /// The margin is nonnegative at `before` and negative at `after`.
    SignChange { before: f64, after: f64 },
    /// A sample is exactly zero and no sample in the report is negative.
    /// `time` is that of the first such sample.
    Grazing { time: f64 },
    /// The first sample is already negative, so there is no bracket.
    InitiallyNegative { time: f64 },
}

/// Failure to read the samples or evaluate the margin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrossingError {
    /// A sampled or evaluated margin is NaN.
    NanMargin { time: f64 },
    /// A sample time is nonfinite or not later than the one before it.
    InvalidTime { index: usize },
}

/// Finds the first zero or negative contact and bisects a sign change.
///
/// `samples` holds `(time, margin)` pairs in increasing time order.
/// `margin` is called at most `max_evaluations` times, inside that interval.
///
/// A sign change takes precedence over an earlier grazing contact. Only the
/// first sign change is reported, and samples after the first negative one are
/// not inspected. Several crossings inside one sample interval are not
/// detected, and neither is a grazing contact between samples.
pub fn first_crossing(
    samples: &[(f64, f64)],
    margin: impl Fn(f64) -> f64,
    max_evaluations: usize,
) -> Result<Option<Crossing>, CrossingError> {
    let mut before = None;
    let mut touch = None;
    for (index, &(time, value)) in samples.iter().enumerate() {
        if !time.is_finite() || before.is_some_and(|before| time <= before) {
            return Err(CrossingError::InvalidTime { index });
        }
        if value.is_nan() {
            return Err(CrossingError::NanMargin { time });
        }
        if value < 0.0 {
            return match before {
                Some(before) => bisect(before, time, margin, max_evaluations).map(Some),
                None => Ok(Some(Crossing::InitiallyNegative { time })),
            };
        }
        if value == 0.0 {
            touch = touch.or(Some(time));
        }
        before = Some(time);
    }
    Ok(touch.map(|time| Crossing::Grazing { time }))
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
        if value.is_nan() {
            return Err(CrossingError::NanMargin { time });
        }
        if value < 0.0 {
            after = time;
        } else {
            before = time;
        }
    }
    Ok(Crossing::SignChange { before, after })
}
