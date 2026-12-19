use crate::{problem::is_finite, QpProblem};
use aegis_linalg::{AegisError, ColVec};

/// Why a candidate warm start could not be validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmStartError {
    InvalidProblem(AegisError),
    NonFinitePrimal,
    InvalidTolerance,
    TooManyActiveRows,
    RowOutOfRange { row: usize },
    DuplicateRow { row: usize },
    Infeasible { row: usize },
    NotTight { row: usize },
    ZeroRow { row: usize },
    DependentRow { row: usize },
    NonFiniteArithmetic { row: usize },
}

fn validate_primal<const N: usize, const M: usize>(
    problem: &QpProblem<N, M>,
    primal: &ColVec<N>,
) -> Result<[f64; M], WarmStartError> {
    problem.validate().map_err(WarmStartError::InvalidProblem)?;
    if !is_finite(primal) {
        return Err(WarmStartError::NonFinitePrimal);
    }

    let mut residuals = [0.0; M];
    for (row, residual) in residuals[..problem.active_rows].iter_mut().enumerate() {
        let value: f64 = problem.a.data[row]
            .iter()
            .zip(&primal.data)
            .map(|(&coefficient, &[coordinate])| coefficient * coordinate)
            .sum();
        *residual = value - problem.b.data[row][0];
        if !residual.is_finite() {
            return Err(WarmStartError::NonFiniteArithmetic { row });
        }
        if *residual > 0.0 {
            return Err(WarmStartError::Infeasible { row });
        }
    }
    Ok(residuals)
}

fn append_independent_row<const N: usize>(
    mut candidate: [f64; N],
    row: usize,
    tolerance: f64,
    basis: &mut [([f64; N], usize)],
    count: usize,
) -> Result<(), WarmStartError> {
    let scale = candidate.iter().fold(0.0_f64, |max, x| max.max(x.abs()));
    if scale == 0.0 {
        return Err(WarmStartError::ZeroRow { row });
    }
    for value in &mut candidate {
        *value /= scale;
    }

    // Each stored row has a unit pivot and zeros at all earlier pivots.
    for (previous, pivot) in &basis[..count] {
        let factor = candidate[*pivot];
        for (value, coefficient) in candidate.iter_mut().zip(previous) {
            *value -= factor * coefficient;
        }
        candidate[*pivot] = 0.0;
    }

    let mut pivot = 0;
    let mut magnitude = 0.0;
    for (column, value) in candidate.iter().enumerate() {
        if !value.is_finite() {
            return Err(WarmStartError::NonFiniteArithmetic { row });
        }
        if value.abs() > magnitude {
            pivot = column;
            magnitude = value.abs();
        }
    }
    if magnitude <= tolerance {
        return Err(WarmStartError::DependentRow { row });
    }

    let divisor = candidate[pivot];
    for value in &mut candidate {
        *value /= divisor;
    }
    basis[count] = (candidate, pivot);
    Ok(())
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Validates a feasible primal point and a subset of populated constraint rows.
    ///
    /// All populated inequalities must hold without slack. Selected rows may be
    /// below their bounds by at most the finite, nonnegative `tightness_tolerance`.
    /// Each selected row is scaled by its largest absolute coefficient. Its
    /// largest remaining coefficient after elimination in selection order must
    /// exceed `rank_tolerance`, which must be finite and strictly between zero and one.
    pub fn validate_warm_start(
        &self,
        primal: &ColVec<N>,
        active: &[usize],
        tightness_tolerance: f64,
        rank_tolerance: f64,
    ) -> Result<(), WarmStartError> {
        if !tightness_tolerance.is_finite()
            || tightness_tolerance < 0.0
            || !(rank_tolerance > 0.0 && rank_tolerance < 1.0)
        {
            return Err(WarmStartError::InvalidTolerance);
        }
        let residuals = validate_primal(self, primal)?;
        if active.len() > N.min(self.active_rows) {
            return Err(WarmStartError::TooManyActiveRows);
        }

        let mut seen = [false; M];
        let mut basis = [([0.0; N], 0); N];
        for (count, &row) in active.iter().enumerate() {
            if row >= self.active_rows {
                return Err(WarmStartError::RowOutOfRange { row });
            }
            if seen[row] {
                return Err(WarmStartError::DuplicateRow { row });
            }
            seen[row] = true;
            if residuals[row].abs() > tightness_tolerance {
                return Err(WarmStartError::NotTight { row });
            }
            append_independent_row(self.a.data[row], row, rank_tolerance, &mut basis, count)?;
        }
        Ok(())
    }
}
