//! Diagnostics for the difference between a nominal and an accepted control.

use crate::fallback::{FallbackReason, FilterOutcome};
use aegis_linalg::ColVec;

/// Why the accepted control differs from the nominal control, if it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionReason {
    /// The checked solution equals the nominal control exactly.
    Unchanged,
    /// The checked solution differs from the nominal control, even by rounding.
    Projection,
    /// The braking action was selected, whatever its distance from nominal.
    Fallback(FallbackReason),
    /// A nominal or accepted value of an optimal outcome is not finite.
    NonFinite,
}

/// Record of one filter invocation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Correction<const N: usize> {
    pub nominal: ColVec<N>,
    pub accepted: ColVec<N>,
    /// Euclidean length of `nominal - accepted`; not finite if an input is not.
    pub norm: f64,
    pub reason: CorrectionReason,
}

impl<const N: usize> Correction<N> {
    /// Records the nominal control and the outcome it produced.
    pub fn new(nominal: ColVec<N>, outcome: &FilterOutcome<N>) -> Self {
        let finite = |v: &ColVec<N>| v.data.iter().all(|[x]| x.is_finite());
        let (accepted, reason) = match *outcome {
            FilterOutcome::Optimal(control) if !finite(&nominal) || !finite(&control) => {
                (control, CorrectionReason::NonFinite)
            }
            FilterOutcome::Optimal(control) if control == nominal => {
                (control, CorrectionReason::Unchanged)
            }
            FilterOutcome::Optimal(control) => (control, CorrectionReason::Projection),
            FilterOutcome::FallbackBraking { control, reason } => {
                (control, CorrectionReason::Fallback(reason))
            }
        };
        Self {
            nominal,
            accepted,
            norm: distance(&nominal, &accepted),
            reason,
        }
    }

    /// Replaces every field with the record of a new invocation.
    pub fn update(&mut self, nominal: ColVec<N>, outcome: &FilterOutcome<N>) {
        *self = Self::new(nominal, outcome);
    }
}

// Scaling by the largest difference keeps the squares in range.
fn distance<const N: usize>(left: &ColVec<N>, right: &ColVec<N>) -> f64 {
    let pairs = left.data.iter().zip(&right.data);
    let differences = pairs.map(|([a], [b])| a - b);
    let largest = differences
        .clone()
        .fold(0.0, |most: f64, d| most.max(d.abs()));
    // `max` skips NaN, so check for it before trusting `largest`.
    if differences.clone().any(f64::is_nan) {
        return f64::NAN;
    }
    if largest == 0.0 || largest.is_infinite() {
        return largest;
    }
    let squared: f64 = differences.map(|d| (d / largest) * (d / largest)).sum();
    // `core` has no square root; Newton from an exponent-halving seed.
    let mut root = f64::from_bits((squared.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..6 {
        root = 0.5 * (root + squared / root);
    }
    largest * root
}
