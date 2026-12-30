use crate::{
    BlockingStepError, ConstantRowError, CycleReport, DirectionError, KktResiduals, ReleaseError,
    WarmStartError,
};
use aegis_linalg::{AegisError, ColVec};

/// Failure to obtain a checked active-set solution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveSetError {
    IterationLimitReached,
    /// An all-zero row has a negative bound. The index is the original row.
    ConstantRowInfeasible {
        row: usize,
    },
    FeasibleStart(AegisError),
    Direction(DirectionError),
    BlockingStep(BlockingStepError),
    Release(ReleaseError),
    Certificate(AegisError),
    Step(WarmStartError),
}

/// A checked primal-dual solution with multipliers in original row order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveSetSolution<const N: usize, const M: usize> {
    pub primal: ColVec<N>,
    pub multipliers: ColVec<M>,
    pub residuals: KktResiduals,
}

/// An accepted transition in one active-set iteration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActiveSetStep {
    Advance {
        fraction: f64,
        blocker: Option<usize>,
    },
    Release {
        row: usize,
    },
}

/// Fixed storage for the active-set primal iterate and working row indices.
///
/// The layout excludes the borrowed problem, returned solution, and temporary
/// stack storage used by the solver and its helpers.
pub struct ActiveSetWorkspace<const N: usize, const M: usize> {
    primal: ColVec<N>,
    rows: [usize; M],
}

impl<const N: usize, const M: usize> ActiveSetWorkspace<N, M> {
    /// Size in bytes for these capacities on the current target.
    pub const SIZE: usize = core::mem::size_of::<Self>();
    /// Alignment in bytes on the current target.
    pub const ALIGN: usize = core::mem::align_of::<Self>();

    /// Creates reusable storage for a cold solve.
    pub const fn new() -> Self {
        Self {
            primal: ColVec { data: [[0.0]; N] },
            rows: [0; M],
        }
    }
}

impl<const N: usize, const M: usize> Default for ActiveSetWorkspace<N, M> {
    fn default() -> Self {
        Self::new()
    }
}

const TIGHTNESS: f64 = 1e-7;
const RANK: f64 = 1e-12;
// Accepted transitions retained for cycle detection; longer cycles go unseen.
const CYCLE_WINDOW: usize = 16;

struct CycleLog<const M: usize> {
    // Retained working sets, each with the objective change since its visit.
    visits: [([bool; M], f64); CYCLE_WINDOW],
    len: usize,
    step: usize,
    first: Option<CycleReport>,
}

impl<const M: usize> CycleLog<M> {
    const fn new() -> Self {
        Self {
            visits: [([false; M], 0.0); CYCLE_WINDOW],
            len: 0,
            step: 0,
            first: None,
        }
    }

    fn record(&mut self, set: [bool; M], change: f64) {
        let Self {
            visits,
            len,
            step,
            first,
        } = self;
        for (_, sum) in visits.iter_mut().take(*len) {
            *sum += change;
        }
        let stalled = |&(seen, sum): &([bool; M], f64)| seen == set && sum >= 0.0;
        *first = first.or_else(|| {
            let slot = visits.iter().take(*len).position(stalled)?;
            let first_visit = *step - *len + slot;
            Some(CycleReport {
                step: *step,
                first_visit,
            })
        });
        if *len == CYCLE_WINDOW {
            // Drops the oldest visit. `rotate_left` would leave a panic path.
            let mut moved = (set, 0.0);
            for visit in visits.iter_mut().rev() {
                core::mem::swap(visit, &mut moved);
            }
            *len -= 1;
        }
        if let Some(visit) = visits.get_mut(*len) {
            *visit = (set, 0.0);
            *len += 1;
        }
        *step += 1;
    }
}

impl<const N: usize, const M: usize> crate::QpProblem<N, M> {
    /// Solves with separate budgets for phase-one projections and search iterations.
    ///
    /// Each search iteration checks the current iterate and can perform one
    /// working-set transition. A zero search budget returns exhaustion before
    /// any row is examined. Constant rows are classified before phase one,
    /// and the first impossible one is reported by its original index. Phase one requires strict feasibility for nonconstant rows.
    pub fn solve_active_set(
        &self,
        phase_one_budget: usize,
        max_iter: usize,
    ) -> Result<ActiveSetSolution<N, M>, ActiveSetError> {
        self.solve_active_set_with_trace(phase_one_budget, max_iter, |_| {})
    }

    /// Solves with the same budgets and reports each accepted transition.
    ///
    /// Advance fractions include feasibility backoff, before active-row correction.
    /// Blocker and release indices refer to the original inequality rows.
    pub fn solve_active_set_with_trace(
        &self,
        phase_one_budget: usize,
        max_iter: usize,
        trace: impl FnMut(ActiveSetStep),
    ) -> Result<ActiveSetSolution<N, M>, ActiveSetError> {
        self.solve_active_set_with_trace_in(
            phase_one_budget,
            max_iter,
            &mut ActiveSetWorkspace::new(),
            trace,
        )
    }

    /// Solves with caller-provided storage and reports each accepted transition.
    ///
    /// The same workspace can be reused after success or error. Pass a no-op
    /// callback to discard the accepted transitions.
    pub fn solve_active_set_with_trace_in(
        &self,
        phase_one_budget: usize,
        max_iter: usize,
        workspace: &mut ActiveSetWorkspace<N, M>,
        trace: impl FnMut(ActiveSetStep),
    ) -> Result<ActiveSetSolution<N, M>, ActiveSetError> {
        self.solve_active_set_with_trace_and_cycle_in(
            phase_one_budget,
            max_iter,
            workspace,
            &mut None,
            trace,
        )
    }

    /// Like [`Self::solve_active_set_with_trace_in`], and also reports cycling.
    ///
    /// `cycle` is cleared, then set only with `IterationLimitReached`, to the
    /// first working set seen again without a strictly lower objective. Steps
    /// are zero-based accepted transitions, within the last 16. The comparison
    /// is on the change since the earlier visit, summed over the transitions
    /// accepted after it, with no tolerance, so a stall that rounds strictly
    /// lower is not reported. Each change and sum is rounded in `f64`, so a
    /// small decrease can still be lost inside one transition or beside much
    /// larger changes of both signs. A sum that is NaN is not reported. A NaN
    /// change is never recorded and turns exhaustion into
    /// `Certificate(NonFiniteInput)`.
    pub fn solve_active_set_with_trace_and_cycle_in(
        &self,
        phase_one_budget: usize,
        max_iter: usize,
        workspace: &mut ActiveSetWorkspace<N, M>,
        cycle: &mut Option<CycleReport>,
        mut trace: impl FnMut(ActiveSetStep),
    ) -> Result<ActiveSetSolution<N, M>, ActiveSetError> {
        *cycle = None;
        use ActiveSetError::*;
        if max_iter == 0 {
            return Err(IterationLimitReached);
        }
        self.classify_constant_rows().map_err(|error| match error {
            ConstantRowError::Input(error) => FeasibleStart(error),
            ConstantRowError::Infeasible { row } => ConstantRowInfeasible { row },
        })?;
        let ActiveSetWorkspace { primal, rows } = workspace;
        *primal = self
            .feasible_start(phase_one_budget)
            .map_err(FeasibleStart)?;
        let mut previous = *primal;
        let mut count = 0;
        let mut log = CycleLog::new();
        let mut nan = false;
        let mut record = |x: &ColVec<N>, rows: &[usize]| {
            let change = self.objective_change(&previous, x);
            previous = *x;
            if change.is_nan() {
                nan = true;
                return;
            }
            let mut set = [false; M];
            for &row in rows {
                if let Some(member) = set.get_mut(row) {
                    *member = true;
                }
            }
            log.record(set, change);
        };
        const FULL: ActiveSetError = Step(WarmStartError::TooManyActiveRows);
        for _ in 0..max_iter {
            let active = rows.get(..count).ok_or(FULL)?;
            let direction = self
                .search_direction(primal, active, TIGHTNESS, RANK)
                .map_err(Direction)?;
            let multipliers = direction.multipliers;
            let residuals = self
                .kkt_residuals(primal, &multipliers)
                .map_err(Certificate)?;
            if residuals.passes() {
                return Ok(ActiveSetSolution {
                    primal: *primal,
                    multipliers,
                    residuals,
                });
            }
            if residuals.stationarity < 1e-7 {
                if let Some(row) = self
                    .select_release_row(primal, active, &multipliers, TIGHTNESS, RANK, 1e-9)
                    .map_err(Release)?
                {
                    let slot = active
                        .iter()
                        .position(|&index| index == row)
                        .ok_or(Step(WarmStartError::RowOutOfRange { row }))?;
                    // Moves the released row behind the retained ones, in order.
                    let mut moved = row;
                    for entry in rows.iter_mut().take(count).skip(slot).rev() {
                        core::mem::swap(entry, &mut moved);
                    }
                    count = count.saturating_sub(1);
                    record(primal, rows.get(..count).ok_or(FULL)?);
                    trace(ActiveSetStep::Release { row });
                    continue;
                }
            }
            let step = self
                .blocking_step_excluding(primal, &direction.step, active)
                .map_err(BlockingStep)?;
            if let Some(row) = step.row {
                *rows.get_mut(count).ok_or(FULL)? = row;
                count += 1;
            }
            let active = rows.get(..count).ok_or(FULL)?;
            let fraction = self.advance_feasibly(primal, &direction.step, active, step.fraction)?;
            record(primal, active);
            trace(ActiveSetStep::Advance {
                fraction,
                blocker: step.row,
            });
        }
        if nan {
            return Err(Certificate(AegisError::NonFiniteInput));
        }
        *cycle = log.first;
        Err(IterationLimitReached)
    }

    /// Evaluates the objective at `x` minus the objective at `start`.
    fn objective_change(&self, start: &ColVec<N>, x: &ColVec<N>) -> f64 {
        let terms = self.h.data.iter().zip(&self.c.data);
        let points = start.data.iter().zip(&x.data);
        let mut change = 0.0;
        for ((row, &[c]), (&[from], &[to])) in terms.zip(points) {
            let product: f64 = row
                .iter()
                .zip(start.data.iter().zip(&x.data))
                .map(|(&h, (&[s], &[z]))| h * (s + 0.5 * (z - s)))
                .sum();
            change += (to - from) * (c + product);
        }
        change
    }

    fn advance_feasibly(
        &self,
        primal: &mut ColVec<N>,
        direction: &ColVec<N>,
        active: &[usize],
        mut fraction: f64,
    ) -> Result<f64, ActiveSetError> {
        // A blocking fraction can round onto the infeasible side of the face.
        // Retry from the original point so tentative steps never accumulate error.
        let mut retries = 8;
        loop {
            let mut candidate = *primal;
            for ([value], &[delta]) in candidate.data.iter_mut().zip(&direction.data) {
                *value += fraction * delta;
            }
            let mut validation = self.validate_warm_start(&candidate, active, TIGHTNESS, RANK);
            // Each correction can affect other rows, so validate the entire point again.
            for _ in active {
                let Err(WarmStartError::Infeasible { row }) = validation else {
                    break;
                };
                if !active.contains(&row) {
                    break;
                }
                self.restore_active_bound(&mut candidate, row, active)
                    .map_err(ActiveSetError::Step)?;
                validation = self.validate_warm_start(&candidate, active, TIGHTNESS, RANK);
            }
            match validation {
                Ok(()) => {
                    *primal = candidate;
                    return Ok(fraction);
                }
                Err(WarmStartError::Infeasible { .. }) if retries > 0 && fraction > 0.0 => {
                    retries -= 1;
                    fraction = fraction.next_down();
                }
                Err(error) => return Err(ActiveSetError::Step(error)),
            }
        }
    }

    fn restore_active_pair(
        &self,
        candidate: &mut ColVec<N>,
        rows: [usize; 2],
        active: &[usize],
    ) -> Result<(), WarmStartError> {
        let mut exact = [0.0; 2];
        let mut inward = [0.0; 2];
        let mut normals = [[0.0; N]; 2];
        for (slot, row) in rows.into_iter().enumerate() {
            let (coefficients, bound) = self.row(row)?;
            let scale = coefficients.iter().fold(0.0_f64, |max, a| max.max(a.abs()));
            let products = coefficients
                .iter()
                .zip(&candidate.data)
                .map(|(&a, &[x])| a * x);
            let value: f64 = products.clone().sum();
            // Allow for dot-product rounding.
            let relative_margin = (N as f64 + 2.0) * f64::EPSILON;
            let margin: f64 = products.map(|p| relative_margin * p.abs()).sum();
            let residual = bound - value;
            exact[slot] = residual / scale;
            inward[slot] = (residual - margin) / scale;
            normals[slot] = coefficients.map(|a| a / scale);
        }
        let [a, b] = normals;
        let mut determinant = 0.0_f64;
        let mut columns = (0, 0);
        for i in 0..N {
            for j in i + 1..N {
                let minor = a[i] * b[j] - a[j] * b[i];
                if minor.abs() > determinant.abs() {
                    determinant = minor;
                    columns = (i, j);
                }
            }
        }
        let [row, other] = rows;
        if determinant.abs() <= RANK {
            return Err(WarmStartError::DependentRow { row: other });
        }
        let (i, j) = columns;
        for (target, rhs) in [exact, inward].into_iter().enumerate() {
            let mut repaired = *candidate;
            repaired.data[i][0] += (rhs[0] * b[j] - a[j] * rhs[1]) / determinant;
            repaired.data[j][0] += (a[i] * rhs[1] - rhs[0] * b[i]) / determinant;
            if !repaired.data[i][0].is_finite() || !repaired.data[j][0].is_finite() {
                return Err(WarmStartError::NonFiniteArithmetic { row });
            }
            // Prefer the exact target. The caller validates the inward attempt.
            if target == 1
                || self
                    .validate_warm_start(&repaired, active, TIGHTNESS, RANK)
                    .is_ok()
            {
                *candidate = repaired;
                break;
            }
        }
        Ok(())
    }

    fn coefficient(&self, row: usize, column: usize) -> f64 {
        let row = self.a.data.get(row);
        row.and_then(|row| row.get(column)).copied().unwrap_or(0.0)
    }

    fn restore_active_bound(
        &self,
        candidate: &mut ColVec<N>,
        row: usize,
        active: &[usize],
    ) -> Result<(), WarmStartError> {
        let (coefficients, bound) = self.row(row)?;
        let (mut pivot, &largest) = coefficients
            .iter()
            .enumerate()
            .filter(|&(_, &value)| value != 0.0)
            .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
            .ok_or(WarmStartError::ZeroRow { row })?;
        if active.len() > 1 {
            // Prefer a coordinate whose inward motion preserves the other faces.
            // Compare relative magnitudes without multiplying subnormal coefficients.
            if let Some((inward, _)) = coefficients
                .iter()
                .enumerate()
                .filter(|&(column, &value)| {
                    value.abs() / largest.abs() > RANK
                        && active.iter().all(|&face| {
                            let other = self.coefficient(face, column);
                            other == 0.0 || other.is_sign_positive() == value.is_sign_positive()
                        })
                })
                .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
            {
                pivot = inward;
            } else if let Some(other) = active.iter().copied().find(|&face| {
                let value = self.coefficient(face, pivot);
                value != 0.0 && value.is_sign_positive() != largest.is_sign_positive()
            }) {
                return self.restore_active_pair(candidate, [row, other], active);
            }
        }
        let outside = WarmStartError::RowOutOfRange { row };
        let &coefficient = coefficients.get(pivot).ok_or(outside)?;
        let remainder: f64 = coefficients
            .iter()
            .zip(&candidate.data)
            .enumerate()
            .filter(|&(column, _)| column != pivot)
            .map(|(_, (&a, &[x]))| a * x)
            .sum();
        let [coordinate] = candidate.data.get_mut(pivot).ok_or(outside)?;
        let restored = (bound - remainder) / coefficient;
        if active.len() > 1 && restored.is_finite() {
            // Reordering the dot product for reconstruction can round outward.
            *coordinate = if coefficient > 0.0 {
                coordinate.min(restored)
            } else {
                coordinate.max(restored)
            };
        } else {
            *coordinate = restored;
        }

        // Reconstruction can round outside the original inequality. Check with
        // the same accumulation order as warm-start validation before nudging.
        for _ in 0..8 {
            let value: f64 = coefficients
                .iter()
                .zip(&candidate.data)
                .map(|(&a, &[x])| a * x)
                .sum();
            if !value.is_finite() {
                return Err(WarmStartError::NonFiniteArithmetic { row });
            }
            if value <= bound {
                break;
            }
            let [coordinate] = candidate.data.get_mut(pivot).ok_or(outside)?;
            *coordinate = if coefficient > 0.0 {
                coordinate.next_down()
            } else {
                coordinate.next_up()
            };
        }
        // The caller revalidates every row, including after the last nudge.
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Records `sets` different one-row working sets, then the first one again.
    fn revisit(sets: usize) -> Option<CycleReport> {
        let mut log = CycleLog::<18>::new();
        for row in (0..sets).chain([0]) {
            log.record(core::array::from_fn(|member| member == row), 0.0);
        }
        log.first
    }

    #[test]
    fn window_keeps_exactly_sixteen_transitions() {
        let kept = CycleReport {
            step: 16,
            first_visit: 0,
        };
        assert_eq!(revisit(16), Some(kept));
        assert_eq!(revisit(17), None);
    }
}
