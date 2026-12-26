use crate::support::SupportError;
use crate::SimplexError;
use aegis_linalg::ColVec;

/// Reason a query ended without an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GjkStop {
    /// The caller's iteration bound was reached.
    IterationLimit,
    /// A support point repeated before the distance converged.
    DuplicateSupport,
}

/// Result of a bounded separating-distance query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GjkOutcome {
    /// The shapes are apart, with one closest point on each.
    Separated {
        distance: f64,
        left: ColVec<3>,
        right: ColVec<3>,
    },
    /// The separation is zero within 1e-9. Overlapping shapes also end here
    /// because penetration depth is not computed. On curved shapes the
    /// witnesses of a grazing contact are accurate to about 1e-5.
    Touching { left: ColVec<3>, right: ColVec<3> },
    /// No distance is available.
    Unresolved(GjkStop),
}

/// Invalid input or arithmetic failure during a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GjkError {
    /// A support mapping failed.
    Support(SupportError),
    /// The simplex reduction failed.
    Simplex(SimplexError),
}
