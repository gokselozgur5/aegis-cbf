use aegis_linalg::{ColVec, Mat};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QpProblem<const N: usize, const M: usize> {
    pub h: Mat<N, N>,       // Symmetric positive-definite cost matrix H
    pub c: ColVec<N>,       // Linear objective vector c
    pub a: Mat<M, N>,       // Inequality constraint matrix A (A z <= b)
    pub b: ColVec<M>,       // Inequality upper-bound vector b
    pub active_rows: usize, // Runtime active row count (active_rows <= M)
}
