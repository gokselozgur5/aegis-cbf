/// State, objective center, actuator configuration, and solver budgets for one step.
///
/// Coefficients in the workspace must already describe this state. The state
/// has four components and is checked for finiteness before solving.
/// The workspace defines the cost `0.5 (u - nominal)^T H (u - nominal) + c^T u`
/// and up to eight constraints on the absolute control `u`.
#[repr(C, align(8))]
pub struct ShieldInput {
    pub state: [f64; 4],
    pub nominal: [f64; 4],
    pub lower: [f64; 4],
    pub upper: [f64; 4],
    pub braking: [f64; 4],
    pub phase_one_budget: u32,
    pub iteration_budget: u32,
}

impl ShieldInput {
    /// Maximum number of iterations accepted for either solver phase.
    pub const MAX_BUDGET: u32 = 1024;
}
