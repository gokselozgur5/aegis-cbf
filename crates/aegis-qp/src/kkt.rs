/// Residuals for a candidate solution to a quadratic program with inequalities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KktResiduals {
    /// Infinity norm of the Lagrangian gradient.
    pub stationarity: f64,
    /// Maximum positive inequality violation.
    pub primal_violation: f64,
    /// Smallest multiplier among populated rows, or zero when there are none.
    pub min_multiplier: f64,
    /// Maximum absolute product of a multiplier and its inequality residual.
    pub complementarity: f64,
}

impl KktResiduals {
    /// Checks the repository's stationarity, feasibility and complementarity tolerances.
    pub fn passes(&self) -> bool {
        self.stationarity < 1e-7
            && self.primal_violation < 1e-7
            && self.min_multiplier >= -1e-9
            && self.complementarity < 1e-7
    }
}
