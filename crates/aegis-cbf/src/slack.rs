//! Quadratic slack for soft control inequalities.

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
    /// The output needs one extra variable and two extra rows per soft row.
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

    /// Appends `K` soft rows, each with its own slack costing `weights[i] * slack[i]^2`.
    ///
    /// Row order is active hard rows, soft rows, slack lower bounds, then zero padding.
    /// The caller supplies a symmetric positive-definite control Hessian.
    /// Only the active prefix of the input inequality storage is read.
    pub fn with_soft_rows<const K: usize, const Z: usize, const R: usize>(
        &self,
        rows: [LyapunovRow<N>; K],
        weights: [f64; K],
    ) -> Result<QpCoefficients<Z, R>, SlackError> {
        let hard = self.active_rows;
        let total = K.checked_mul(2).and_then(|n| n.checked_add(hard));
        let Some(active_rows) = total.filter(|&total| hard <= M && total <= R) else {
            return Err(SlackError::InvalidDimensions);
        };
        if N == 0 || N.checked_add(K) != Some(Z) {
            return Err(SlackError::InvalidDimensions);
        }
        for weight in weights {
            if !weight.is_finite() || weight <= 0.0 {
                return Err(SlackError::InvalidWeight);
            }
            if !(2.0 * weight).is_finite() {
                return Err(SlackError::PenaltyOverflow);
            }
        }
        if self
            .h
            .data
            .iter()
            .flatten()
            .chain(self.c.data.iter().flatten())
            .chain(self.a.data[..hard].iter().flatten())
            .chain(self.b.data[..hard].iter().flatten())
            .chain(rows.iter().flat_map(|row| &row.a.data[0]))
            .chain(rows.iter().map(|row| &row.b))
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
        c[..N].copy_from_slice(&self.c.data);
        for (dst, src) in a[..hard].iter_mut().zip(&self.a.data) {
            dst[..N].copy_from_slice(src);
        }
        b[..hard].copy_from_slice(&self.b.data[..hard]);
        for (i, (row, weight)) in rows.iter().zip(weights).enumerate() {
            h[N + i][N + i] = 2.0 * weight;
            a[hard + i][..N].copy_from_slice(&row.a.data[0]);
            a[hard + i][N + i] = -1.0;
            b[hard + i] = [row.b];
            a[hard + K + i][N + i] = -1.0;
        }
        Ok(QpCoefficients {
            h: Mat { data: h },
            c: Mat { data: c },
            a: Mat { data: a },
            b: Mat { data: b },
            active_rows,
        })
    }
}
