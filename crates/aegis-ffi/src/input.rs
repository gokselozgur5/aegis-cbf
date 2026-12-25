/// State, objective center, actuator configuration, and solver budgets for one step.
///
/// Coefficients in the workspace must already describe this state. The state
/// has four components and is checked for finiteness before solving.
/// The workspace defines the cost `0.5 (u - nominal)^T H (u - nominal) + c^T u`
/// and up to eight constraints on the absolute control `u`.
#[repr(C, align(8))]
pub struct ShieldInput {
    pub state: [f64; Self::MAX_STATES],
    pub nominal: [f64; Self::MAX_CONTROLS],
    pub lower: [f64; Self::MAX_CONTROLS],
    pub upper: [f64; Self::MAX_CONTROLS],
    pub braking: [f64; Self::MAX_CONTROLS],
    pub phase_one_budget: u32,
    pub iteration_budget: u32,
}

impl ShieldInput {
    /// Number of state components in the C input layout.
    pub const MAX_STATES: usize = 4;
    /// Number of control channels in the C input and output layouts.
    pub const MAX_CONTROLS: usize = 4;

    /// Maximum number of iterations accepted for either solver phase.
    pub const MAX_BUDGET: u32 = 1024;
}
