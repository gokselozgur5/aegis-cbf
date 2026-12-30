use crate::{AegisError, ColVec, Mat};

/// Scalar solve failure at a specific right-hand-side column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchSolveError {
    /// Zero-based index of the first failing column.
    pub column: usize,
    /// Error returned by the scalar solve.
    pub error: AegisError,
}

/// Fixed-size factors of a symmetric positive-definite matrix after diagonal damping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ldlt<const N: usize> {
    lower: Mat<N, N>,
    diagonal: ColVec<N>,
    damping: f64,
    // Diagonal of the matrix first factored, plus the diagonal held before
    // each accepted downdate; bounds the roundoff accumulated in the factors.
    scale: ColVec<N>,
}

impl<const N: usize> Ldlt<N> {
    /// Returns the unit lower triangular factor.
    pub fn lower(&self) -> &Mat<N, N> {
        &self.lower
    }

    /// Returns the entries of the diagonal factor.
    pub fn diagonal(&self) -> &ColVec<N> {
        &self.diagonal
    }

    /// Returns the shift requested on each diagonal entry, zero in strict mode.
    pub fn damping(&self) -> f64 {
        self.damping
    }

    /// Subtracts `vector * vector.transpose()` from the factored matrix,
    /// including any existing damping, in quadratic time.
    ///
    /// Returns `NotPositiveDefinite` if the result loses positive definiteness
    /// or is too close to singularity to resolve at working precision. The
    /// roundoff bound grows with each accepted downdate; factoring the current
    /// matrix again resets it.
    /// Returns `NonFiniteInput` for non-finite input or intermediate arithmetic.
    /// On error, the original factor remains available for solves.
    ///
    /// # Refusal range
    ///
    /// Besides a nonpositive intermediate value, a downdate is refused when the
    /// computed `1 - v^T A^-1 v` is at most
    /// `2 (N+1)^2 eps (1 + sum_i scale_i z_i^2)`, where `z = A^-1 v`, `A` is the
    /// current matrix and `eps` is `f64::EPSILON`. A valid downdate inside this
    /// range is refused too.
    ///
    /// Factoring sets `scale_i` to the diagonal entry `a_ii`, including damping
    /// (raised to `f64::MIN_POSITIVE` in coupled rows). Each accepted downdate
    /// adds `a_ii / (2 (N+1)^2)`, taken from the matrix before that downdate,
    /// so the range stays wide after the matrix has become smaller.
    pub fn rank_one_downdate(&mut self, vector: &ColVec<N>) -> Result<(), AegisError> {
        if !vector.data.iter().all(|[value]| value.is_finite()) {
            return Err(AegisError::NonFiniteInput);
        }

        let mut updated = *self;
        let mut residual = *vector;
        let mut remaining = 1.0;
        for column in 0..N {
            let entry = residual.data[column][0];
            if entry == 0.0 {
                continue;
            }
            let pivot = updated.diagonal.data[column][0];
            let ratio = entry / pivot;
            // After eliminating this column, the Schur complement subtracts
            // the residual outer product scaled by the reciprocal of next.
            let next = remaining - entry * ratio;
            if !next.is_finite() {
                return Err(AegisError::NonFiniteInput);
            }
            if next <= 0.0 {
                return Err(AegisError::NotPositiveDefinite);
            }
            let new_pivot = pivot * (next / remaining);
            if new_pivot <= 0.0 {
                return Err(AegisError::NotPositiveDefinite);
            }
            updated.diagonal.data[column][0] = new_pivot;

            for (row, [value]) in updated.lower.data[column + 1..]
                .iter_mut()
                .zip(&mut residual.data[column + 1..])
            {
                *value -= row[column] * entry;
                row[column] -= (ratio / next) * *value;
                if !value.is_finite() || !row[column].is_finite() {
                    return Err(AegisError::NonFiniteInput);
                }
            }
            remaining = next;
        }
        if remaining <= self.singularity_tolerance(vector)? {
            return Err(AegisError::NotPositiveDefinite);
        }
        updated.accumulate_scale(self);
        *self = updated;
        Ok(())
    }

    // Every downdate rounds at the size of the matrix it starts from, and that
    // error stays behind when later downdates make the matrix smaller.
    fn accumulate_scale(&mut self, before: &Self) {
        // Cancels the factor in the tolerance: one downdate adds eps a_ii.
        let terms = N as f64 + 1.0;
        let share = (2.0 * terms * terms).recip();
        for (row, [scale]) in self.scale.data.iter_mut().enumerate() {
            let entries = &before.lower.data[row][..=row];
            let diagonal: f64 = entries
                .iter()
                .zip(&before.diagonal.data)
                .map(|(&entry, &[pivot])| (entry * pivot) * entry)
                .sum();
            // Saturate so that a zero weight cannot turn the bound into NaN.
            *scale = (*scale + diagonal * share).min(f64::MAX);
        }
    }

    // Roundoff bound on 1 - v^T A^-1 v. A backward error of order
    // N eps sqrt(a_ii a_jj) in the factors, and the matching error in v, move
    // it by at most order N eps (1 + sum |z_i| sqrt(a_ii))^2, z = A^-1 v.
    // Cauchy-Schwarz bounds that square without needing a square root.
    fn singularity_tolerance(&self, vector: &ColVec<N>) -> Result<f64, AegisError> {
        let solution = self.solve(vector)?;
        let mut weight = 1.0;
        for (&[z], &[scale]) in solution.data.iter().zip(&self.scale.data) {
            weight += (scale * z.abs()) * z.abs();
        }
        let terms = N as f64 + 1.0;
        Ok(2.0 * terms * terms * f64::EPSILON * weight)
    }

    /// Solves the factored system, including any diagonal damping.
    ///
    /// Returns `NonFiniteInput` for a non-finite right-hand side or intermediate result.
    pub fn solve(&self, rhs: &ColVec<N>) -> Result<ColVec<N>, AegisError> {
        let mut solution = *rhs;
        let lower = &self.lower.data;

        // Solve L y = b.
        for (row, entries) in lower.iter().enumerate() {
            let (known, remaining) = solution.data.split_at_mut(row);
            let value = &mut remaining[0][0];
            for (&coefficient, &[previous]) in entries.iter().zip(known.iter()) {
                *value -= coefficient * previous;
            }
            if !value.is_finite() {
                return Err(AegisError::NonFiniteInput);
            }
        }

        // Solve D z = y.
        for ([value], &[pivot]) in solution.data.iter_mut().zip(&self.diagonal.data) {
            *value /= pivot;
            if !value.is_finite() {
                return Err(AegisError::NonFiniteInput);
            }
        }

        // Solve L^T x = z.
        for row in (0..N).rev() {
            let (current, known) = solution.data.split_at_mut(row + 1);
            let value = &mut current[row][0];
            for (entries, &[next]) in lower[row + 1..].iter().zip(known.iter()) {
                *value -= entries[row] * next;
            }
            if !value.is_finite() {
                return Err(AegisError::NonFiniteInput);
            }
        }
        Ok(solution)
    }

    /// Solves for each right-hand-side column in ascending column order.
    ///
    /// On error, completed solutions remain in `output`. The failing column
    /// and all subsequent columns retain their original output values.
    pub fn solve_batch<const C: usize>(
        &self,
        rhs: &Mat<N, C>,
        output: &mut Mat<N, C>,
    ) -> Result<(), BatchSolveError> {
        for column in 0..C {
            let rhs_column = Mat {
                data: core::array::from_fn(|row| [rhs.data[row][column]]),
            };
            let solution = self
                .solve(&rhs_column)
                .map_err(|error| BatchSolveError { column, error })?;
            for (row, [value]) in output.data.iter_mut().zip(solution.data) {
                row[column] = value;
            }
        }
        Ok(())
    }
}

fn check_symmetric<const N: usize>(matrix: &Mat<N, N>) -> Result<(), AegisError> {
    if !matrix.data.iter().flatten().all(|value| value.is_finite()) {
        return Err(AegisError::NonFiniteInput);
    }

    for (row, values) in matrix.data.iter().enumerate() {
        for (column, &value) in values[..row].iter().enumerate() {
            if value != matrix.data[column][row] {
                return Err(AegisError::NotPositiveDefinite);
            }
        }
    }
    Ok(())
}

fn schur_entry(mut value: f64, left: &[f64], right: &[f64], diagonal: &[[f64; 1]]) -> f64 {
    for ((&left, &right), &[pivot]) in left.iter().zip(right).zip(diagonal) {
        value -= (left * pivot) * right;
    }
    value
}

// An index outside the storage. Unreachable; an error keeps it from being a panic.
const OUTSIDE: AegisError = AegisError::NonFiniteInput;

fn fill_lower_row<const N: usize>(
    entries: &mut [f64; N],
    input: &[f64; N],
    previous: &[[f64; N]],
    diagonal: &ColVec<N>,
) -> Result<(), AegisError> {
    let columns = previous.iter().zip(input).zip(&diagonal.data).enumerate();
    for (column, ((other, &start), &[pivot])) in columns {
        let (known, rest) = entries.split_at_mut_checked(column).ok_or(OUTSIDE)?;
        let residual = schur_entry(start, known, other, &diagonal.data);
        let value = residual / pivot;
        if !value.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        *rest.first_mut().ok_or(OUTSIDE)? = value;
    }
    Ok(())
}

// Compute z^2 * diagonal / pivot while avoiding an intermediate z^2.
fn diagonal_ratio(diagonal: f64, weight: f64, pivot: f64) -> f64 {
    if weight <= 1.0 {
        return (diagonal * weight * weight) / pivot;
    }

    let ratio = diagonal / pivot;
    if ratio > 0.0 {
        return (ratio * weight) * weight;
    }

    // Recover a ratio that would round to zero before amplification.
    let weighted = diagonal * weight;
    let ratio = weighted / pivot;
    if ratio > 0.0 {
        ratio * weight
    } else {
        (weighted * weight) / pivot
    }
}

fn inverse_row<const N: usize>(
    row: usize,
    previous: &[[f64; N]],
    entries: &[f64; N],
) -> Result<[f64; N], AegisError> {
    let mut weights = [0.0; N];
    *weights.get_mut(row).ok_or(OUTSIDE)? = 1.0;

    // Solve the unit triangular prefix L^T z = e_row backwards.
    for (column, &entry) in entries.iter().enumerate().take(row).rev() {
        let mut weight = -entry;
        for (lower, &known) in previous.iter().zip(&weights).skip(column + 1) {
            weight -= lower.get(column).copied().unwrap_or(f64::NAN) * known;
        }
        if !weight.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        *weights.get_mut(column).ok_or(OUTSIDE)? = weight;
    }
    Ok(weights)
}

fn factor<const N: usize>(matrix: &Mat<N, N>, damping: f64) -> Result<Ldlt<N>, AegisError> {
    check_symmetric(matrix)?;
    let mut factors = Ldlt {
        lower: Mat {
            data: [[0.0; N]; N],
        },
        diagonal: ColVec {
            data: [[0.0; 1]; N],
        },
        damping,
        scale: ColVec {
            data: [[0.0; 1]; N],
        },
    };
    for (row, input) in matrix.data.iter().enumerate() {
        let (previous, remaining) = factors.lower.data.split_at_mut(row);
        let entries = remaining.first_mut().ok_or(OUTSIDE)?;
        fill_lower_row(entries, input, previous, &factors.diagonal)?;
        let prefix = entries.get(..row).ok_or(OUTSIDE)?;
        let shifted_diagonal = input.get(row).ok_or(OUTSIDE)? + damping;
        let pivot = schur_entry(shifted_diagonal, prefix, prefix, &factors.diagonal.data);
        if !shifted_diagonal.is_finite() || !pivot.is_finite() {
            return Err(AegisError::NonFiniteInput);
        }
        if shifted_diagonal <= 0.0 || pivot <= 0.0 {
            return Err(AegisError::NotPositiveDefinite);
        }
        let weights = inverse_row(row, previous, entries)?;
        // Scale accumulated roundoff by z^T diag(A + damping I) z.
        // Accumulate ratios to the pivot so the unscaled bound cannot overflow.
        let limit = (4.0 * row.max(1) as f64 * f64::EPSILON).recip();
        // Coupled subnormal products still round to the smallest representable
        // step, so use the normal-range boundary to bound that absolute error.
        let coupled = prefix.iter().any(|&entry| entry != 0.0);
        let mut scale = 0.0;
        for (index, (&weight, line)) in weights.iter().zip(&matrix.data).enumerate().take(row + 1) {
            let diagonal = line.get(index).ok_or(OUTSIDE)? + damping;
            let error_scale = if coupled {
                diagonal.max(f64::MIN_POSITIVE)
            } else {
                diagonal
            };
            let ratio = diagonal_ratio(error_scale, weight.abs(), pivot);
            if !ratio.is_finite() || ratio >= limit - scale {
                return Err(AegisError::NotPositiveDefinite);
            }
            scale += ratio;
            if index == row {
                *factors.scale.data.get_mut(row).ok_or(OUTSIDE)? = [error_scale];
            }
        }
        *factors.diagonal.data.get_mut(row).ok_or(OUTSIDE)? = [pivot];
        *entries.get_mut(row).ok_or(OUTSIDE)? = 1.0;
    }
    Ok(factors)
}

/// Factors a finite symmetric positive-definite matrix without damping.
///
/// Returns `NonFiniteInput` for non-finite entries or arithmetic overflow
/// and `NotPositiveDefinite` for asymmetry or a nonpositive pivot, including
/// positive residuals within the roundoff threshold. Coupled subnormal
/// pivots may be unresolved at the available floating-point precision.
pub fn ldlt<const N: usize>(matrix: &Mat<N, N>) -> Result<Ldlt<N>, AegisError> {
    factor(matrix, 0.0)
}

/// Factors a finite symmetric matrix after adding `eps` to each diagonal entry.
///
/// Returns `NonFiniteInput` for non-finite entries or damping, or arithmetic
/// overflow. Returns `NotPositiveDefinite` for finite damping below `1e-9`,
/// asymmetry, or a pivot after damping that is nonpositive within roundoff.
pub fn ldlt_damped<const N: usize>(matrix: &Mat<N, N>, eps: f64) -> Result<Ldlt<N>, AegisError> {
    if !eps.is_finite() {
        return Err(AegisError::NonFiniteInput);
    }
    if eps < 1e-9 {
        return Err(AegisError::NotPositiveDefinite);
    }
    factor(matrix, eps)
}
