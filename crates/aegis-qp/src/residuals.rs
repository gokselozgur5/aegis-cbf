/// Infinity-norm primal and dual ADMM residuals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdmmResiduals {
    /// Maximum absolute consensus violation `A x - z`.
    pub primal: f64,
    /// Maximum absolute dual step `rho A^T (z - z_prev)`.
    pub dual: f64,
}

impl AdmmResiduals {
    /// True when both residuals are finite and at most `tolerance`.
    pub fn meets(&self, tolerance: f64) -> bool {
        self.primal.is_finite()
            && self.dual.is_finite()
            && self.primal <= tolerance
            && self.dual <= tolerance
    }
}
