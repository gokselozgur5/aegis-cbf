//! Independent reciprocal safety decisions on one shared snapshot.

/// Failure to evaluate or advance a local snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalError {
    /// A body field or configuration value is NaN or infinite.
    NonFiniteInput { id: u32 },
    /// Two bodies share the same simulated identity.
    DuplicateIdentity { id: u32 },
    /// The snapshot or a local constraint buffer is full.
    CapacityExceeded,
    /// Radius, gain, timestep, bounds, or iteration cap is invalid.
    InvalidConfig,
    /// The processing order is not a permutation of snapshot indices.
    InvalidOrder,
    /// Neighbor assembly failed.
    Neighbor(crate::neighbors::NeighborError),
    /// Pair-share allocation failed.
    Share(crate::share::ShareError),
    /// Constraint composition failed.
    Compose(crate::compose::ComposeError),
    /// A local decision cannot satisfy the reciprocal constraints.
    InfeasibleDecision { id: u32 },
}

/// One simulated body in a shared snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Stable simulated identity.
    pub id: u32,
    /// Position in the shared snapshot.
    pub position: [f64; 3],
    /// Nominal velocity used as the local command seed.
    pub velocity: [f64; 3],
    /// Nonnegative responsibility weight.
    pub weight: f64,
}

/// Shared limits for one independent local decision step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalConfig {
    /// Combined collision radius.
    pub radius: f64,
    /// Positive class-K gain on the pairwise barrier.
    pub alpha: f64,
    /// Positive integration step used after every decision.
    pub dt: f64,
    /// Inclusive lower command limits.
    pub lower: [f64; 3],
    /// Inclusive upper command limits.
    pub upper: [f64; 3],
    /// Bound on local projection iterations.
    pub max_iter: usize,
}

/// Outcome of one body's independent local decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionStatus {
    /// The projected command satisfies every local row.
    Feasible,
    /// No command in the iteration budget satisfied the local rows.
    Infeasible,
}

/// One body's command after a local decision on the shared snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalDecision {
    /// Stable simulated identity.
    pub id: u32,
    /// Last projected command, even when the decision is infeasible.
    pub command: [f64; 3],
    /// Whether the command satisfied the local rows.
    pub status: DecisionStatus,
}

/// Fixed-capacity snapshot of bodies ordered by identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot<const N: usize> {
    bodies: [Option<Body>; N],
    count: usize,
}

impl<const N: usize> Snapshot<N> {
    /// Returns the number of bodies in the snapshot.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns the body stored at `index`, if that slot is occupied.
    pub fn body(&self, index: usize) -> Option<Body> {
        if index < self.count {
            self.bodies[index]
        } else {
            None
        }
    }
}

/// Independent decisions stored in snapshot identity order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecisionSet<const N: usize> {
    decisions: [Option<LocalDecision>; N],
    count: usize,
}

impl<const N: usize> DecisionSet<N> {
    /// Returns the number of stored decisions.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns the decision stored at `index`, if that slot is occupied.
    pub fn decision(&self, index: usize) -> Option<LocalDecision> {
        if index < self.count {
            self.decisions[index]
        } else {
            None
        }
    }
}

fn finite3(values: [f64; 3]) -> bool {
    values.iter().all(|value| value.is_finite())
}

/// Copies bodies into a snapshot ordered by identity.
pub fn snapshot<const N: usize>(bodies: &[Body]) -> Result<Snapshot<N>, LocalError> {
    if bodies.len() > N {
        return Err(LocalError::CapacityExceeded);
    }
    for (index, body) in bodies.iter().enumerate() {
        if !finite3(body.position) || !finite3(body.velocity) || !body.weight.is_finite() {
            return Err(LocalError::NonFiniteInput { id: body.id });
        }
        if body.weight < 0.0 {
            return Err(LocalError::InvalidConfig);
        }
        if bodies[..index].iter().any(|other| other.id == body.id) {
            return Err(LocalError::DuplicateIdentity { id: body.id });
        }
    }
    let mut set = Snapshot {
        bodies: [None; N],
        count: 0,
    };
    for body in bodies {
        let mut slot = set.count;
        while slot > 0 {
            match set.bodies[slot - 1] {
                Some(previous) if previous.id > body.id => {
                    set.bodies[slot] = set.bodies[slot - 1];
                    slot -= 1;
                }
                _ => break,
            }
        }
        set.bodies[slot] = Some(*body);
        set.count += 1;
    }
    Ok(set)
}
