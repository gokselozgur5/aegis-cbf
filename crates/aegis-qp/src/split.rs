use aegis_linalg::ColVec;

/// Primal, projected split, and scaled dual iterates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdmmIterates<const N: usize, const M: usize> {
    pub x: ColVec<N>,
    pub z: ColVec<M>,
    pub u: ColVec<M>,
}
