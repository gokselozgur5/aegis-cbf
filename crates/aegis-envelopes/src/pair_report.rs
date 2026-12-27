//! Complementary pair margins after independent local decisions.

use crate::local::{Body, DecisionSet, DecisionStatus, LocalConfig, LocalDecision, Snapshot};
use crate::share::allocate;

fn finite3(values: [f64; 3]) -> bool {
    values.iter().all(|value| value.is_finite())
}

fn validate_config(config: LocalConfig) -> Result<(), PairReportError> {
    if !config.radius.is_finite()
        || !config.alpha.is_finite()
        || !config.dt.is_finite()
        || !finite3(config.lower)
        || !finite3(config.upper)
    {
        return Err(PairReportError::InvalidConfig);
    }
    if config.radius < 0.0 || config.alpha <= 0.0 || config.dt <= 0.0 || config.max_iter == 0 {
        return Err(PairReportError::InvalidConfig);
    }
    if config
        .lower
        .iter()
        .zip(config.upper)
        .any(|(lower, upper)| *lower > upper)
    {
        return Err(PairReportError::InvalidConfig);
    }
    Ok(())
}

fn pair_barrier(ego: Body, other: Body, radius: f64) -> Result<([f64; 3], f64), PairReportError> {
    let delta = [
        ego.position[0] - other.position[0],
        ego.position[1] - other.position[1],
        ego.position[2] - other.position[2],
    ];
    let separation = delta.iter().map(|value| value * value).sum::<f64>();
    let barrier = separation - radius * radius;
    if !finite3(delta) || !barrier.is_finite() {
        return Err(PairReportError::NonFiniteInput { id: ego.id });
    }
    Ok((delta, barrier))
}

fn lie_pair(delta: [f64; 3], command: [f64; 3], sign: f64) -> f64 {
    sign * 2.0 * (delta[0] * command[0] + delta[1] * command[1] + delta[2] * command[2])
}

/// Absolute slack of the pair checks.
///
/// The reconstruction check follows rounding: its tolerance is the larger of
/// this value and `16 * EPSILON * (|left| + |right| + |alpha * barrier|)`.
/// The violation check `direct < -PAIR_TOL` stays absolute.
const PAIR_TOL: f64 = 1e-7;

fn classify(
    contribution_i: Option<f64>,
    contribution_j: Option<f64>,
    direct: f64,
    term: f64,
) -> PairFlag {
    match (contribution_i, contribution_j) {
        (Some(left), Some(right)) => {
            let sum = left + right;
            let tol = PAIR_TOL.max(16.0 * f64::EPSILON * (left.abs() + right.abs() + term));
            if !sum.is_finite() || (sum - direct).abs() > tol || direct < -PAIR_TOL {
                PairFlag::Inconsistent
            } else {
                PairFlag::Consistent
            }
        }
        _ => PairFlag::Missing,
    }
}

fn checked_command(command: [f64; 3], id: u32) -> Result<[f64; 3], PairReportError> {
    if finite3(command) {
        Ok(command)
    } else {
        Err(PairReportError::NonFiniteInput { id })
    }
}

fn oriented_commands(
    left: Body,
    right: Body,
    command_left: Option<[f64; 3]>,
    command_right: Option<[f64; 3]>,
) -> (Body, Body, Option<[f64; 3]>, Option<[f64; 3]>) {
    if left.id <= right.id {
        (left, right, command_left, command_right)
    } else {
        (right, left, command_right, command_left)
    }
}

fn share_contribution(
    delta: [f64; 3],
    command: [f64; 3],
    sign: f64,
    gamma: f64,
    alpha: f64,
    barrier: f64,
    id: u32,
) -> Result<f64, PairReportError> {
    let command = checked_command(command, id)?;
    let value = lie_pair(delta, command, sign) + gamma * alpha * barrier;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(PairReportError::NonFiniteInput { id })
    }
}

fn optional_contribution(
    delta: [f64; 3],
    command: Option<[f64; 3]>,
    sign: f64,
    gamma: f64,
    alpha: f64,
    barrier: f64,
    id: u32,
) -> Result<Option<f64>, PairReportError> {
    command
        .map(|value| share_contribution(delta, value, sign, gamma, alpha, barrier, id))
        .transpose()
}

fn pair_direct(
    delta: [f64; 3],
    ui: Option<[f64; 3]>,
    uj: Option<[f64; 3]>,
    alpha: f64,
    barrier: f64,
    i: u32,
    j: u32,
) -> Result<f64, PairReportError> {
    match (ui, uj) {
        (Some(left), Some(right)) => {
            let left = checked_command(left, i)?;
            let right = checked_command(right, j)?;
            let value = lie_pair(delta, left, 1.0) + lie_pair(delta, right, -1.0) + alpha * barrier;
            if value.is_finite() {
                Ok(value)
            } else {
                Err(PairReportError::NonFiniteInput { id: i })
            }
        }
        _ => Ok(0.0),
    }
}

/// Failure to report complementary pair margins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairReportError {
    /// A body field, command, or configuration value is NaN or infinite.
    NonFiniteInput { id: u32 },
    /// The snapshot, decision set, or pair buffer is incomplete or oversized.
    CapacityExceeded,
    /// Radius, gain, timestep, bounds, or iteration cap is invalid.
    InvalidConfig,
    /// A snapshot body has no matching local decision.
    MissingDecision { id: u32 },
    /// A local decision is not accepted.
    InfeasibleDecision { id: u32 },
    /// Pair-share allocation failed.
    Share(crate::share::ShareError),
}

/// Classification of one complementary pair after independent decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairFlag {
    /// Both contributions are present and their sum matches the direct inequality.
    Consistent,
    /// One or both pair contributions are absent.
    Missing,
    /// The contributions are present but do not reconstruct the pair inequality.
    Inconsistent,
}

/// Complementary margins for one unordered pair on a shared snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairMargin {
    /// Lower simulated identity in the pair.
    pub i: u32,
    /// Higher simulated identity in the pair.
    pub j: u32,
    /// Body `i` contribution, absent when that input is missing.
    pub contribution_i: Option<f64>,
    /// Body `j` contribution, absent when that input is missing.
    pub contribution_j: Option<f64>,
    /// Direct pair inequality evaluated from both accepted commands.
    pub direct: f64,
    /// Missing, inconsistent, or consistent reconstruction.
    pub flag: PairFlag,
}

/// Fixed-capacity pair margins ordered by identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairReport<const P: usize> {
    pairs: [Option<PairMargin>; P],
    count: usize,
}

impl<const P: usize> PairReport<P> {
    /// Returns the number of stored pair margins.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns the pair stored at `index`, if that slot is occupied.
    pub fn pair(&self, index: usize) -> Option<PairMargin> {
        if index < self.count {
            self.pairs[index]
        } else {
            None
        }
    }
}

/// Evaluates both commands against one shared pre-step pair snapshot.
pub fn evaluate_pair(
    left: Body,
    right: Body,
    command_left: Option<[f64; 3]>,
    command_right: Option<[f64; 3]>,
    config: LocalConfig,
) -> Result<PairMargin, PairReportError> {
    validate_config(config)?;
    let (ego, other, ui, uj) = oriented_commands(left, right, command_left, command_right);
    if ego.id == other.id {
        return Err(PairReportError::CapacityExceeded);
    }
    for body in [ego, other] {
        if !finite3(body.position) || !body.weight.is_finite() {
            return Err(PairReportError::NonFiniteInput { id: body.id });
        }
    }
    let share = allocate(ego.weight, other.weight).map_err(PairReportError::Share)?;
    let (delta, barrier) = pair_barrier(ego, other, config.radius)?;
    let contribution_i = optional_contribution(
        delta,
        ui,
        1.0,
        share.gamma_ij,
        config.alpha,
        barrier,
        ego.id,
    )?;
    let contribution_j = optional_contribution(
        delta,
        uj,
        -1.0,
        share.gamma_ji,
        config.alpha,
        barrier,
        other.id,
    )?;
    let direct = pair_direct(delta, ui, uj, config.alpha, barrier, ego.id, other.id)?;
    Ok(PairMargin {
        i: ego.id,
        j: other.id,
        contribution_i,
        contribution_j,
        direct,
        flag: classify(
            contribution_i,
            contribution_j,
            direct,
            (config.alpha * barrier).abs(),
        ),
    })
}

fn accepted_command(decision: LocalDecision) -> Result<[f64; 3], PairReportError> {
    if decision.status != DecisionStatus::Feasible {
        return Err(PairReportError::InfeasibleDecision { id: decision.id });
    }
    checked_command(decision.command, decision.id)
}

fn decision_for<const N: usize>(
    decisions: &DecisionSet<N>,
    id: u32,
) -> Result<LocalDecision, PairReportError> {
    for index in 0..decisions.count() {
        if let Some(decision) = decisions.decision(index) {
            if decision.id == id {
                return Ok(decision);
            }
        }
    }
    Err(PairReportError::MissingDecision { id })
}

/// Reports every complementary pair from one shared pre-step snapshot.
pub fn report<const N: usize, const P: usize>(
    snapshot: &Snapshot<N>,
    decisions: &DecisionSet<N>,
    config: LocalConfig,
) -> Result<PairReport<P>, PairReportError> {
    validate_config(config)?;
    if decisions.count() != snapshot.count() {
        return Err(PairReportError::CapacityExceeded);
    }
    let n = snapshot.count();
    if n.saturating_mul(n.saturating_sub(1)) / 2 > P {
        return Err(PairReportError::CapacityExceeded);
    }
    let mut out = PairReport {
        pairs: [None; P],
        count: 0,
    };
    for i in 0..n {
        let ego = snapshot.body(i).ok_or(PairReportError::CapacityExceeded)?;
        let ui = accepted_command(decision_for(decisions, ego.id)?)?;
        for j in (i + 1)..n {
            let other = snapshot.body(j).ok_or(PairReportError::CapacityExceeded)?;
            let uj = accepted_command(decision_for(decisions, other.id)?)?;
            out.pairs[out.count] = Some(evaluate_pair(ego, other, Some(ui), Some(uj), config)?);
            out.count += 1;
        }
    }
    Ok(out)
}
