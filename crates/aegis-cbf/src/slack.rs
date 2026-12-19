//! Quadratic slack for a single control Lyapunov inequality.

use aegis_linalg::{ColVec, Mat};

/// Coefficients of `0.5 * z^T H z + c^T z` subject to `A z <= b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QpCoefficients<const N: usize, const M: usize> {
    /// Quadratic objective matrix.
    pub h: Mat<N, N>,
    /// Linear objective vector.
    pub c: ColVec<N>,
    /// Inequality matrix.
    pub a: Mat<M, N>,
    /// Inequality upper bounds.
    pub b: ColVec<M>,
    /// Number of leading inequality rows in use.
    pub active_rows: usize,
}

/// A soft tracking inequality `a * u <= b` before relaxation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LyapunovRow<const N: usize> {
    /// Control coefficients.
    pub a: Mat<1, N>,
    /// Upper bound.
    pub b: f64,
}

/// Failure to augment a hard-constrained QP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlackError {
    /// The output needs one extra variable and room for both appended rows.
    InvalidDimensions,
    /// The weight is nonpositive or nonfinite.
    InvalidWeight,
    /// Doubling the weight overflowed the Hessian coefficient.
    PenaltyOverflow,
    /// At least one input coefficient is nonfinite.
    NonFiniteInput,
}

impl<const N: usize, const M: usize> QpCoefficients<N, M> {
    /// Appends a nonnegative slack to the decision vector with cost `weight * slack^2`.
    ///
    /// Row order is active hard rows, tracking row, slack lower bound, then zero padding.
    /// The caller supplies a symmetric positive-definite control Hessian.
    /// Only the active prefix of the input inequality storage is read.
    pub fn with_lyapunov_slack<const Z: usize, const R: usize>(
        &self,
        tracking: LyapunovRow<N>,
        weight: f64,
    ) -> Result<QpCoefficients<Z, R>, SlackError> {
        let Some(active_rows) = self.active_rows.checked_add(2) else {
            return Err(SlackError::InvalidDimensions);
        };
        if N == 0 || N.checked_add(1) != Some(Z) || self.active_rows > M || active_rows > R {
            return Err(SlackError::InvalidDimensions);
        }
        if !weight.is_finite() || weight <= 0.0 {
            return Err(SlackError::InvalidWeight);
        }
        let penalty = 2.0 * weight;
        if !penalty.is_finite() {
            return Err(SlackError::PenaltyOverflow);
        }
        let soft_row = self.active_rows;
        if self
            .h
            .data
            .iter()
            .flatten()
            .chain(self.c.data.iter().flatten())
            .chain(self.a.data[..soft_row].iter().flatten())
            .chain(self.b.data[..soft_row].iter().flatten())
            .chain(&tracking.a.data[0])
            .chain(core::iter::once(&tracking.b))
            .any(|value| !value.is_finite())
        {
            return Err(SlackError::NonFiniteInput);
        }

        let mut h = [[0.0; Z]; Z];
        let mut c = [[0.0]; Z];
        let mut a = [[0.0; Z]; R];
        let mut b = [[0.0]; R];
        for (dst, src) in h.iter_mut().zip(&self.h.data) {
            dst[..N].copy_from_slice(src);
        }
        h[N][N] = penalty;
        c[..N].copy_from_slice(&self.c.data);
        for (dst, src) in a[..soft_row].iter_mut().zip(&self.a.data) {
            dst[..N].copy_from_slice(src);
        }
        b[..soft_row].copy_from_slice(&self.b.data[..soft_row]);
        a[soft_row][..N].copy_from_slice(&tracking.a.data[0]);
        a[soft_row][N] = -1.0;
        b[soft_row] = [tracking.b];
        a[soft_row + 1][N] = -1.0;
        Ok(QpCoefficients {
            h: Mat { data: h },
            c: Mat { data: c },
            a: Mat { data: a },
            b: Mat { data: b },
            active_rows,
        })
    }
}
