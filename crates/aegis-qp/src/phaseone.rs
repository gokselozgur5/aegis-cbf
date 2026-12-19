use crate::{problem::is_finite, QpProblem};
use aegis_linalg::{AegisError, ColVec, Mat};

impl<const N: usize, const M: usize> QpProblem<N, M> {
    /// Searches from the origin using at most `max_iterations` row projections.
    ///
    /// Every nonconstant populated inequality must hold strictly. Satisfied
    /// constant inequalities are redundant. A zero budget checks the origin.
    pub fn feasible_start(&self, max_iterations: usize) -> Result<ColVec<N>, AegisError> {
        self.validate()?;
        let mut point = Mat { data: [[0.0]; N] };
        let mut remaining = max_iterations;
        loop {
            let mut violation = None;
            for (row, &[bound]) in self.a.data[..self.active_rows].iter().zip(&self.b.data) {
                let scale = row.iter().fold(0.0_f64, |max, a| max.max(a.abs()));
                if scale == 0.0 {
                    if bound < 0.0 {
                        return Err(AegisError::PrimalInfeasible);
                    }
                    continue;
                }
                let value: f64 = row.iter().zip(&point.data).map(|(&a, &[x])| a * x).sum();
                if !value.is_finite() {
                    return Err(AegisError::NonFiniteInput);
                }
                if value >= bound && violation.is_none() {
                    violation = Some((row, bound, value, scale));
                }
            }
            let Some((row, bound, value, scale)) = violation else {
                return Ok(point);
            };
            if remaining == 0 {
                return Err(AegisError::IterationLimitReached);
            }
            remaining -= 1;
            let normal = row.map(|a| a / scale);
            let norm_squared: f64 = normal.iter().map(|a| a * a).sum();
            let step = ((bound.next_down() - value) / scale) / norm_squared;
            for ([x], a) in point.data.iter_mut().zip(normal) {
                *x += step * a;
            }
            if !step.is_finite() || !is_finite(&point) {
                return Err(AegisError::NonFiniteInput);
            }
        }
    }
}
