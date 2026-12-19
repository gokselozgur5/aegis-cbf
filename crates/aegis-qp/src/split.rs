use aegis_linalg::ColVec;

use crate::{AdmmBounds, AdmmPrimal, AdmmStepError, QpProblem};

/// Primal, projected split, and scaled dual iterates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdmmIterates<const N: usize, const M: usize> {
    pub x: ColVec<N>,
    pub z: ColVec<M>,
    pub u: ColVec<M>,
}

impl<const N: usize, const M: usize> AdmmPrimal<N, M> {
    /// Advances one iteration with scaled dual `u = y / rho`.
    ///
    /// Uses `bounds` for projection, independently of `problem.b`.
    /// Use negative infinity for a missing lower bound and positive infinity
    /// for a missing upper bound. Unused rows retain their previous values.
    /// Both the iterates and the cached factor are preserved on error.
    pub fn step_projected(
        &mut self,
        problem: &QpProblem<N, M>,
        bounds: &AdmmBounds<M>,
        rho: f64,
        sigma: f64,
        previous: &AdmmIterates<N, M>,
    ) -> Result<AdmmIterates<N, M>, AdmmStepError> {
        let mut staged = self.clone();
        let mut next = *previous;
        next.x = staged.solve_step(
            problem,
            (rho, sigma),
            &previous.x,
            (&previous.z, &previous.u),
            |z, u| rho * (z - u),
        )?;
        for (row, coefficients) in problem.a.data[..problem.active_rows].iter().enumerate() {
            let ax: f64 = coefficients
                .iter()
                .zip(next.x.data)
                .map(|(a, [x])| a * x)
                .sum();
            let (z, u) = bounds.project_row(row, ax + previous.u.data[row][0])?;
            next.z.data[row][0] = z;
            next.u.data[row][0] = u;
        }
        *self = staged;
        Ok(next)
    }
}
