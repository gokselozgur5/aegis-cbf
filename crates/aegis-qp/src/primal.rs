use crate::{problem::is_finite, AdmmError, AdmmPrimal, QpProblem};
use aegis_linalg::{AegisError, ColVec};

impl<const N: usize, const M: usize> AdmmPrimal<N, M> {
    /// Solves one ADMM primal update with the previous primal iterate `x`,
    /// split iterate `z`, and unscaled dual iterate `y`.
    ///
    /// The right-hand side is `sigma x - c + A^T (rho z - y)`.
    /// Only active constraint rows contribute to the solve.
    pub fn step(
        &mut self,
        problem: &QpProblem<N, M>,
        rho: f64,
        sigma: f64,
        x: &ColVec<N>,
        z: &ColVec<M>,
        y: &ColVec<M>,
    ) -> Result<ColVec<N>, AdmmError> {
        self.solve_step(problem, (rho, sigma), x, (z, y), |split, dual| {
            rho * split - dual
        })
    }

    pub(crate) fn solve_step(
        &mut self,
        problem: &QpProblem<N, M>,
        (rho, sigma): (f64, f64),
        x: &ColVec<N>,
        (z, y): (&ColVec<M>, &ColVec<M>),
        weight: impl Fn(f64, f64) -> f64,
    ) -> Result<ColVec<N>, AdmmError> {
        if !is_finite(x) || !is_finite(z) || !is_finite(y) {
            return Err(AegisError::NonFiniteInput.into());
        }
        let factor = self.factor(problem, rho, sigma)?;
        let mut rhs = problem.c;
        for ([value], [previous]) in rhs.data.iter_mut().zip(x.data) {
            *value = sigma * previous - *value;
        }
        for ((row, [split]), [dual]) in problem.a.data[..problem.active_rows]
            .iter()
            .zip(z.data)
            .zip(y.data)
        {
            let weight = weight(split, dual);
            if !weight.is_finite() {
                return Err(AegisError::NonFiniteInput.into());
            }
            for ([value], coefficient) in rhs.data.iter_mut().zip(row) {
                *value += coefficient * weight;
            }
        }
        Ok(factor.solve(&rhs)?)
    }
}
