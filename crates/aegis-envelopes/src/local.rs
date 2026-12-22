//! Independent reciprocal safety decisions on one shared snapshot.

use crate::boxbounds::BoxBounds;
use crate::compose::{compose, ComposeError, EnvelopeRows, EnvelopeSet};
use crate::neighbors::{assemble, NeighborSample};
use crate::share::allocate;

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

fn validate_config(config: LocalConfig) -> Result<(), LocalError> {
    if !config.radius.is_finite()
        || !config.alpha.is_finite()
        || !config.dt.is_finite()
        || !finite3(config.lower)
        || !finite3(config.upper)
    {
        return Err(LocalError::InvalidConfig);
    }
    if config.radius < 0.0 || config.alpha <= 0.0 || config.dt <= 0.0 || config.max_iter == 0 {
        return Err(LocalError::InvalidConfig);
    }
    if config
        .lower
        .iter()
        .zip(config.upper)
        .any(|(lower, upper)| *lower > upper)
    {
        return Err(LocalError::InvalidConfig);
    }
    Ok(())
}

fn pair_row(
    ego: Body,
    other: Body,
    gamma: f64,
    config: LocalConfig,
) -> Result<([f64; 3], f64), LocalError> {
    let delta = [
        ego.position[0] - other.position[0],
        ego.position[1] - other.position[1],
        ego.position[2] - other.position[2],
    ];
    let separation = delta.iter().map(|value| value * value).sum::<f64>();
    let radius_squared = config.radius * config.radius;
    let barrier = separation - radius_squared;
    let coefficients = [-2.0 * delta[0], -2.0 * delta[1], -2.0 * delta[2]];
    let bound = gamma * config.alpha * barrier;
    if !finite3(delta) || !barrier.is_finite() || !finite3(coefficients) || !bound.is_finite() {
        return Err(LocalError::NonFiniteInput { id: ego.id });
    }
    Ok((coefficients, bound))
}

fn neighbor_samples<const N: usize>(
    snapshot: &Snapshot<N>,
    ego_index: usize,
) -> Result<crate::neighbors::NeighborSet<N>, LocalError> {
    let mut samples = [NeighborSample {
        id: 0,
        position: [0.0; 3],
        velocity: [0.0; 3],
    }; N];
    let mut sample_count = 0;
    for (index, slot) in snapshot.bodies.iter().enumerate().take(snapshot.count) {
        if index == ego_index {
            continue;
        }
        let other = slot.ok_or(LocalError::InvalidOrder)?;
        samples[sample_count] = NeighborSample {
            id: other.id,
            position: other.position,
            velocity: other.velocity,
        };
        sample_count += 1;
    }
    assemble::<N>(&samples[..sample_count]).map_err(LocalError::Neighbor)
}

fn local_rows<const N: usize, const M: usize>(
    snapshot: &Snapshot<N>,
    ego_index: usize,
    config: LocalConfig,
) -> Result<EnvelopeSet<3, M>, LocalError> {
    let ego = snapshot.bodies[ego_index].ok_or(LocalError::InvalidOrder)?;
    let neighbors = neighbor_samples(snapshot, ego_index)?;
    let bounds = BoxBounds::<3, 6>::new(config.lower, config.upper)
        .map_err(|_| LocalError::InvalidConfig)?;
    let mut pair_a = [[0.0; 3]; N];
    let mut pair_b = [[0.0; 1]; N];
    // Process smaller normals first. The dominant component needs no squaring.
    let normal_magnitude = |[x, y, z]: [f64; 3]| x.abs().max(y.abs()).max(z.abs());
    // Treat signed zeros as equal before examining the next physical key.
    let compare = |left: f64, right: f64| {
        if left == right {
            core::cmp::Ordering::Equal
        } else {
            left.total_cmp(&right)
        }
    };
    for row in 0..neighbors.count() {
        let sample = neighbors.row(row).ok_or(LocalError::CapacityExceeded)?;
        let neighbor = (0..snapshot.count)
            .find_map(|index| snapshot.bodies[index].filter(|body| body.id == sample.id))
            .ok_or(LocalError::InvalidOrder)?;
        let share = allocate(ego.weight, neighbor.weight).map_err(LocalError::Share)?;
        let (coefficients, bound) = pair_row(ego, neighbor, share.gamma_ij, config)?;
        pair_a[row] = coefficients;
        pair_b[row] = [bound];
        // Projection is order-sensitive. Order physical rows independently of body labels.
        let magnitude = normal_magnitude(coefficients);
        for previous in (0..row).rev() {
            let ordering = compare(magnitude, normal_magnitude(pair_a[previous]))
                .then_with(|| compare(coefficients[0], pair_a[previous][0]))
                .then_with(|| compare(coefficients[1], pair_a[previous][1]))
                .then_with(|| compare(coefficients[2], pair_a[previous][2]))
                .then_with(|| compare(bound, pair_b[previous][0]));
            if !ordering.is_lt() {
                break;
            }
            pair_a.swap(previous, previous + 1);
            pair_b.swap(previous, previous + 1);
        }
    }
    let box_rows = EnvelopeRows::from_box(&bounds).map_err(LocalError::Compose)?;
    let pair_rows = EnvelopeRows::new(&pair_a[..neighbors.count()], &pair_b[..neighbors.count()])
        .map_err(LocalError::Compose)?;
    compose::<3, M>(&[box_rows, pair_rows]).map_err(|error| match error {
        ComposeError::CapacityExceeded => LocalError::CapacityExceeded,
        other => LocalError::Compose(other),
    })
}

fn clamp_command(command: [f64; 3], config: LocalConfig) -> [f64; 3] {
    [
        command[0].clamp(config.lower[0], config.upper[0]),
        command[1].clamp(config.lower[1], config.upper[1]),
        command[2].clamp(config.lower[2], config.upper[2]),
    ]
}

fn row_violation(coefficients: [f64; 3], bound: f64, command: [f64; 3]) -> f64 {
    coefficients
        .iter()
        .zip(command)
        .map(|(coefficient, value)| coefficient * value)
        .sum::<f64>()
        - bound
}

fn project_command<const M: usize>(
    set: &EnvelopeSet<3, M>,
    nominal: [f64; 3],
    config: LocalConfig,
) -> ([f64; 3], DecisionStatus) {
    let mut command = clamp_command(nominal, config);
    for _ in 0..config.max_iter {
        let mut feasible = true;
        for row in 0..set.active_rows {
            let coefficients = set.a.data[row];
            let bound = set.b.data[row][0];
            let violation = row_violation(coefficients, bound, command);
            if violation <= 1e-12 {
                continue;
            }
            feasible = false;
            let norm_squared = coefficients.iter().map(|value| value * value).sum::<f64>();
            if norm_squared == 0.0 {
                return (command, DecisionStatus::Infeasible);
            }
            for (value, coefficient) in command.iter_mut().zip(coefficients) {
                *value -= violation * coefficient / norm_squared;
            }
            command = clamp_command(command, config);
        }
        if feasible {
            return (command, DecisionStatus::Feasible);
        }
    }
    for row in 0..set.active_rows {
        let coefficients = set.a.data[row];
        let bound = set.b.data[row][0];
        if row_violation(coefficients, bound, command) > 1e-12 {
            return (command, DecisionStatus::Infeasible);
        }
    }
    (command, DecisionStatus::Feasible)
}

fn validate_order(count: usize, order: &[usize]) -> Result<(), LocalError> {
    if order.len() != count {
        return Err(LocalError::InvalidOrder);
    }
    for (index, &slot) in order.iter().enumerate() {
        if slot >= count || order[..index].contains(&slot) {
            return Err(LocalError::InvalidOrder);
        }
    }
    Ok(())
}

/// Computes every local decision from the same snapshot in `order`.
pub fn decide<const N: usize, const M: usize>(
    snapshot: &Snapshot<N>,
    order: &[usize],
    config: LocalConfig,
) -> Result<DecisionSet<N>, LocalError> {
    validate_config(config)?;
    validate_order(snapshot.count, order)?;
    let mut decisions = DecisionSet {
        decisions: [None; N],
        count: snapshot.count,
    };
    for &index in order {
        let ego = snapshot.bodies[index].ok_or(LocalError::InvalidOrder)?;
        let rows = local_rows::<N, M>(snapshot, index, config)?;
        let (command, status) = project_command(&rows, ego.velocity, config);
        decisions.decisions[index] = Some(LocalDecision {
            id: ego.id,
            command,
            status,
        });
    }
    Ok(decisions)
}

/// Advances every body only after every local decision is feasible.
pub fn advance<const N: usize>(
    snapshot: &Snapshot<N>,
    decisions: &DecisionSet<N>,
    dt: f64,
) -> Result<Snapshot<N>, LocalError> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err(LocalError::InvalidConfig);
    }
    if decisions.count != snapshot.count {
        return Err(LocalError::InvalidOrder);
    }
    let mut next = *snapshot;
    for (index, slot) in snapshot.bodies.iter().enumerate().take(snapshot.count) {
        let body = slot.ok_or(LocalError::InvalidOrder)?;
        let decision = decisions.decisions[index].ok_or(LocalError::InvalidOrder)?;
        if decision.status == DecisionStatus::Infeasible {
            return Err(LocalError::InfeasibleDecision { id: body.id });
        }
        let position = [
            body.position[0] + decision.command[0] * dt,
            body.position[1] + decision.command[1] * dt,
            body.position[2] + decision.command[2] * dt,
        ];
        if !finite3(position) || !finite3(decision.command) {
            return Err(LocalError::NonFiniteInput { id: body.id });
        }
        next.bodies[index] = Some(Body {
            id: body.id,
            position,
            velocity: decision.command,
            weight: body.weight,
        });
    }
    Ok(next)
}
