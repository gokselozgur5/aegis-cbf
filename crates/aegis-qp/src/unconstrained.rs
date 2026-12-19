use crate::QpProblem;
use aegis_linalg::{ldlt, AegisError, ColVec, Mat};

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Minimizes `0.5 * z^T H z + c^T z` over all `z`, ignoring inequalities.
    ///
    /// Returns `NotPositiveDefinite` for an asymmetric Hessian or an unusable
    /// positive-definiteness pivot, and `NonFiniteInput` for non-finite objective
    /// data or arithmetic. A finite residual outside the repository's KKT
    /// tolerance returns `KktResidualViolation`.
    pub fn unconstrained_minimum(&self) -> Result<ColVec<N>, AegisError> {
        let factors = ldlt(&self.h)?;
        let rhs = Mat {
            data: self.c.data.map(|[value]| [-value]),
        };
        let candidate = factors.solve(&rhs)?;

        let objective = QpProblem {
            h: self.h,
            c: self.c,
            a: Mat { data: [] },
            b: Mat { data: [] },
            active_rows: 0,
        };
        if !objective
            .kkt_residuals(&candidate, &Mat { data: [] })?
            .passes()
        {
            return Err(AegisError::KktResidualViolation);
        }
        Ok(candidate)
    }
}
