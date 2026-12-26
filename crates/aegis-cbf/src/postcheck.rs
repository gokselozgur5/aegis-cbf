//! Recheck of the hard rows for a command after its output conversion.

use aegis_linalg::{ColVec, Mat};

/// Why the failure action replaced the converted command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostCheckReason {
    /// A component of the converted command was nonfinite.
    NonFiniteCommand,
    /// The active row count was above the row storage capacity.
    RowCapacityExceeded,
    /// The first active hard row that does not hold for the command.
    HardRowViolated { row: usize },
}

/// Command that may be sent after the recheck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PostCheck<const N: usize> {
    /// The converted command, unchanged.
    Accepted(ColVec<N>),
    /// The configured failure action and the reason it was selected.
    Failed {
        command: ColVec<N>,
        reason: PostCheckReason,
    },
}

/// Rechecks `a * u <= b` over the first `active_rows` rows for the value to be sent.
///
/// The comparison is exact, with no tolerance, on the `f64` row sum.
/// A row with a nonfinite coefficient, bound or sum does not hold.
/// The command is never clamped, and `failure` is returned as configured
/// without being checked against the rows.
pub fn recheck<const N: usize, const M: usize>(
    command: ColVec<N>,
    a: &Mat<M, N>,
    b: &ColVec<M>,
    active_rows: usize,
    failure: ColVec<N>,
) -> PostCheck<N> {
    let fail = |reason| PostCheck::Failed {
        command: failure,
        reason,
    };
    if command.data.iter().any(|[value]| !value.is_finite()) {
        return fail(PostCheckReason::NonFiniteCommand);
    }
    if active_rows > M {
        return fail(PostCheckReason::RowCapacityExceeded);
    }
    let violated = (0..active_rows).find(|&row| {
        let coefficients = &a.data[row];
        let [bound] = b.data[row];
        let terms = coefficients.iter().zip(&command.data);
        let sum: f64 = terms.map(|(k, [u])| k * u).sum();
        let finite = coefficients.iter().all(|k| k.is_finite()) && bound.is_finite();
        !(finite && sum.is_finite() && sum <= bound)
    });
    match violated {
        Some(row) => fail(PostCheckReason::HardRowViolated { row }),
        None => PostCheck::Accepted(command),
    }
}
