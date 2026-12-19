use crate::{QpProblem, WarmStartError};
use aegis_linalg::{ldlt, AegisError, ColVec, Mat};

/// Failure to compute an equality-constrained search direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectionError {
    /// The primal point or working set failed validation.
    InvalidWarmStart(WarmStartError),
    /// The Hessian could not be factored in strict mode.
    Hessian(AegisError),
    /// The active Schur complement could not be factored in strict mode.
    SchurComplement(AegisError),
    /// The solve or verification encountered invalid arithmetic or residuals.
    Solve(AegisError),
}

/// Direction and equality multipliers for a validated working set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchDirection<const N: usize, const M: usize> {
    /// Primal step tangent to the working set.
    pub step: ColVec<N>,
    /// Multipliers indexed by original constraint row, with zeros elsewhere.
    pub multipliers: ColVec<M>,
}

impl<const N: usize, const M: usize> QpProblem<N, M> {
    pub fn search_direction(
        &self,
        primal: &ColVec<N>,
        active: &[usize],
        tightness_tolerance: f64,
        rank_tolerance: f64,
    ) -> Result<SearchDirection<N, M>, DirectionError> {
        use DirectionError::{Hessian, InvalidWarmStart, SchurComplement, Solve};
        self.validate_warm_start(primal, active, tightness_tolerance, rank_tolerance)
            .map_err(InvalidWarmStart)?;
        let hessian = ldlt(&self.h).map_err(Hessian)?;
        let mut rhs = self.h.matmul(primal).map_err(Solve)?;
        for ([value], &[linear]) in rhs.data.iter_mut().zip(&self.c.data) {
            *value = -(*value + linear);
        }
        let free_step = hessian.solve(&rhs).map_err(Solve)?;
        let mut schur: [[f64; M]; M] =
            core::array::from_fn(|i| core::array::from_fn(|j| f64::from(u8::from(i == j))));
        let mut dual_rhs = [[0.0]; M];
        for (slot, &row) in active.iter().enumerate() {
            let data = self.a.data[row].map(|x| [x]);
            let inverse_column = hessian.solve(&Mat { data }).map_err(Solve)?;
            dual_rhs[row] = [dot(&self.a.data[row], &free_step)];
            for &other in &active[..=slot] {
                let value = dot(&self.a.data[other], &inverse_column);
                schur[row][other] = value;
                schur[other][row] = value;
            }
        }
        let factors = ldlt(&Mat { data: schur }).map_err(SchurComplement)?;
        let multipliers = factors.solve(&Mat { data: dual_rhs }).map_err(Solve)?;
        for (column, [value]) in rhs.data.iter_mut().enumerate() {
            for &row in active {
                *value -= self.a.data[row][column] * multipliers.data[row][0];
            }
        }
        let step = hessian.solve(&rhs).map_err(Solve)?;
        Ok(SearchDirection { step, multipliers })
    }
}

fn dot<const N: usize>(row: &[f64; N], column: &ColVec<N>) -> f64 {
    row.iter().zip(&column.data).map(|(&a, &[x])| a * x).sum()
}
