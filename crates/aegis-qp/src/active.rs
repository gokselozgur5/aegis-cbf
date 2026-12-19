use crate::{BlockingStepError, DirectionError, KktResiduals, ReleaseError, WarmStartError};
use aegis_linalg::{AegisError, ColVec};

/// Failure to obtain a checked active-set solution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveSetError {
    IterationLimitReached,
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

const TIGHTNESS: f64 = 1e-7;
const RANK: f64 = 1e-12;

impl<const N: usize, const M: usize> crate::QpProblem<N, M> {
    /// Solves with separate budgets for phase-one projections and search iterations.
    ///
    /// Each search iteration checks the current iterate and can perform one
    /// working-set transition. A zero search budget returns exhaustion before
    /// phase one. Phase one requires strict feasibility for nonconstant rows.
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
        mut trace: impl FnMut(ActiveSetStep),
    ) -> Result<ActiveSetSolution<N, M>, ActiveSetError> {
        use ActiveSetError::*;
        if max_iter == 0 {
            return Err(IterationLimitReached);
        }
        let interior = self
            .feasible_start(phase_one_budget)
            .map_err(FeasibleStart)?;
        let mut primal = interior;
        let mut rows = [0; M];
        let mut count = 0;
        for _ in 0..max_iter {
            let active = &rows[..count];
            let direction = self
                .search_direction(&primal, active, TIGHTNESS, RANK)
                .map_err(Direction)?;
            let multipliers = direction.multipliers;
            let residuals = self
                .kkt_residuals(&primal, &multipliers)
                .map_err(Certificate)?;
            if residuals.passes() {
                return Ok(ActiveSetSolution {
                    primal,
                    multipliers,
                    residuals,
                });
            }
            if residuals.stationarity < 1e-7 {
                if let Some(row) = self
                    .select_release_row(&primal, active, &multipliers, TIGHTNESS, RANK, 1e-9)
                    .map_err(Release)?
                {
                    let slot = active
                        .iter()
                        .position(|&index| index == row)
                        .ok_or(Step(WarmStartError::RowOutOfRange { row }))?;
                    rows.copy_within(slot + 1..count, slot);
                    count -= 1;
                    trace(ActiveSetStep::Release { row });
                    continue;
                }
            }
            let step = self
                .blocking_step_excluding(&primal, &direction.step, active)
                .map_err(BlockingStep)?;
            if let Some(row) = step.row {
                rows[count] = row;
                count += 1;
            }
            let fraction = self.advance_feasibly(
                &mut primal,
                &direction.step,
                &rows[..count],
                step.fraction,
                &interior,
            )?;
            trace(ActiveSetStep::Advance {
                fraction,
                blocker: step.row,
            });
        }
        Err(IterationLimitReached)
    }

    fn advance_feasibly(
        &self,
        primal: &mut ColVec<N>,
        direction: &ColVec<N>,
        active: &[usize],
        mut fraction: f64,
        interior: &ColVec<N>,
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
                self.restore_active_bound(&mut candidate, row, active, interior)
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
    ) -> Result<(), WarmStartError> {
        let mut rhs = [0.0; 2];
        let mut normals = [[0.0; N]; 2];
        for (slot, row) in rows.into_iter().enumerate() {
            let coefficients = self.a.data[row];
            let scale = coefficients.iter().fold(0.0_f64, |max, a| max.max(a.abs()));
            let products = coefficients
                .iter()
                .zip(&candidate.data)
                .map(|(&a, &[x])| a * x);
            let value: f64 = products.clone().sum();
            // Allow for dot-product rounding.
            let relative_margin = (N as f64 + 2.0) * f64::EPSILON;
            let margin: f64 = products.map(|p| relative_margin * p.abs()).sum();
            rhs[slot] = ((self.b.data[row][0] - value) - margin) / scale;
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
        let x = candidate.data[i][0] + (rhs[0] * b[j] - a[j] * rhs[1]) / determinant;
        let y = candidate.data[j][0] + (a[i] * rhs[1] - rhs[0] * b[i]) / determinant;
        if !x.is_finite() || !y.is_finite() {
            return Err(WarmStartError::NonFiniteArithmetic { row });
        }
        candidate.data[i] = [x];
        candidate.data[j] = [y];
        Ok(())
    }

    fn restore_active_bound(
        &self,
        candidate: &mut ColVec<N>,
        row: usize,
        active: &[usize],
        interior: &ColVec<N>,
    ) -> Result<(), WarmStartError> {
        let coefficients = &self.a.data[row];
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
                            let other = self.a.data[face][column];
                            other == 0.0 || other.is_sign_positive() == value.is_sign_positive()
                        })
                })
                .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
            {
                pivot = inward;
            } else if let [first, second] = *active {
                return self.restore_active_pair(candidate, [first, second]);
            } else {
                // A blend toward the strict start moves inward on all tight
                // faces together, including the prospective blocker.
                let dot = |point: &ColVec<N>| -> f64 {
                    coefficients
                        .iter()
                        .zip(&point.data)
                        .map(|(&a, &[x])| a * x)
                        .sum()
                };
                let value = dot(candidate);
                let gap = value - dot(interior);
                if gap.is_finite() && gap > 0.0 {
                    let crossing = (value - self.b.data[row][0]) / gap;
                    let weight = (2.0 * crossing).clamp(2.0 * f64::EPSILON, 1.0);
                    for ([x], &[inside]) in candidate.data.iter_mut().zip(&interior.data) {
                        *x = (1.0 - weight) * *x + weight * inside;
                    }
                    return Ok(());
                }
            }
        }
        let coefficient = coefficients[pivot];
        let remainder: f64 = coefficients
            .iter()
            .zip(&candidate.data)
            .enumerate()
            .filter(|&(column, _)| column != pivot)
            .map(|(_, (&a, &[x]))| a * x)
            .sum();
        let bound = self.b.data[row][0];
        let coordinate = &mut candidate.data[pivot][0];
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
            let coordinate = &mut candidate.data[pivot][0];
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
