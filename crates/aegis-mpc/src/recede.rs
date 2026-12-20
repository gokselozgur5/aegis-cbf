use aegis_linalg::ColVec;
use aegis_qp::{AdmmBounds, AdmmIterates, AdmmPrimal, AdmmSolveError, QpProblem};

use crate::{
    BoxBounds, CondenseError, LinearModel, PredictionError, PredictionMap, TrackingTerm,
};

/// Bounded ADMM settings for one receding-horizon solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecedingSettings {
    pub rho: f64,
    pub sigma: f64,
    pub tolerance: f64,
    pub max_iter: usize,
}

/// Failure to advance the receding-horizon controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecedingError {
    ZeroDimension,
    EmptyHorizon,
    CapacityExceeded,
    StageCountMismatch,
    InvalidSettings,
    NonFinite,
    Condense(CondenseError),
    Prediction(PredictionError),
    Solver(AdmmSolveError),
    Infeasible { row: usize },
}

impl From<CondenseError> for RecedingError {
    fn from(error: CondenseError) -> Self {
        Self::Condense(error)
    }
}

impl From<PredictionError> for RecedingError {
    fn from(error: PredictionError) -> Self {
        Self::Prediction(error)
    }
}

impl From<AdmmSolveError> for RecedingError {
    fn from(error: AdmmSolveError) -> Self {
        Self::Solver(error)
    }
}

/// Last solver outcome retained by the controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecedingStatus {
    Idle,
    Solved { iterations: usize },
    Failed(RecedingError),
}

/// Open-loop controls retained after a successful solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecedingPlan<const NU: usize, const H: usize> {
    pub controls: [ColVec<NU>; H],
    pub first: ColVec<NU>,
    pub iterations: usize,
}

/// Bounded receding-horizon controller over a condensed linear model.
#[derive(Clone)]
pub struct RecedingHorizon<
    const NX: usize,
    const NU: usize,
    const H: usize,
    const N: usize,
    const M: usize,
> {
    models: [LinearModel<NX, NU>; H],
    state_terms: [TrackingTerm<NX>; H],
    input_terms: [TrackingTerm<NU>; H],
    terminal: TrackingTerm<NX>,
    state_bounds: [BoxBounds<NX>; H],
    input_bounds: [BoxBounds<NU>; H],
    horizon: usize,
    settings: RecedingSettings,
    primal: AdmmPrimal<N, M>,
    plan: Option<RecedingPlan<NU, H>>,
    status: RecedingStatus,
}

impl<const NX: usize, const NU: usize, const H: usize, const N: usize, const M: usize>
    RecedingHorizon<NX, NU, H, N, M>
{
    /// Last successful open-loop plan, if the latest update solved.
    pub fn plan(&self) -> Option<&RecedingPlan<NU, H>> {
        self.plan.as_ref()
    }

    /// Solver status from the latest update.
    pub fn status(&self) -> RecedingStatus {
        self.status
    }

    fn validate(
        models: &[LinearModel<NX, NU>],
        state_terms: &[TrackingTerm<NX>],
        input_terms: &[TrackingTerm<NU>],
        state_bounds: &[BoxBounds<NX>],
        input_bounds: &[BoxBounds<NU>],
        settings: RecedingSettings,
    ) -> Result<usize, RecedingError> {
        let horizon = models.len();
        if NX == 0 || NU == 0 {
            return Err(RecedingError::ZeroDimension);
        }
        if horizon == 0 {
            return Err(RecedingError::EmptyHorizon);
        }
        if horizon > H {
            return Err(RecedingError::CapacityExceeded);
        }
        if [state_terms.len(), input_terms.len(), state_bounds.len(), input_bounds.len()]
            .iter()
            .any(|&len| len != horizon)
        {
            return Err(RecedingError::StageCountMismatch);
        }
        horizon
            .checked_mul(NU)
            .filter(|&count| count <= N)
            .ok_or(RecedingError::CapacityExceeded)?;
        NX.checked_add(NU)
            .and_then(|axes| axes.checked_mul(horizon))
            .and_then(|axes| axes.checked_mul(2))
            .filter(|&rows| rows <= M)
            .ok_or(RecedingError::CapacityExceeded)?;
        if !(settings.rho.is_finite()
            && settings.rho > 0.0
            && settings.sigma.is_finite()
            && settings.sigma > 0.0
            && settings.tolerance.is_finite()
            && settings.tolerance >= 0.0
            && settings.max_iter > 0)
        {
            return Err(RecedingError::InvalidSettings);
        }
        Ok(horizon)
    }

    /// Builds a controller from one model, cost and bound per horizon step.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        models: &[LinearModel<NX, NU>],
        state_terms: &[TrackingTerm<NX>],
        input_terms: &[TrackingTerm<NU>],
        terminal: TrackingTerm<NX>,
        state_bounds: &[BoxBounds<NX>],
        input_bounds: &[BoxBounds<NU>],
        settings: RecedingSettings,
    ) -> Result<Self, RecedingError> {
        let horizon = Self::validate(
            models,
            state_terms,
            input_terms,
            state_bounds,
            input_bounds,
            settings,
        )?;
        let mut stored_models = [models[0]; H];
        stored_models[..horizon].copy_from_slice(models);
        let mut stored_state_terms = [state_terms[0]; H];
        stored_state_terms[..horizon].copy_from_slice(state_terms);
        let mut stored_input_terms = [input_terms[0]; H];
        stored_input_terms[..horizon].copy_from_slice(input_terms);
        let mut stored_state_bounds = [state_bounds[0]; H];
        stored_state_bounds[..horizon].copy_from_slice(state_bounds);
        let mut stored_input_bounds = [input_bounds[0]; H];
        stored_input_bounds[..horizon].copy_from_slice(input_bounds);
        Ok(Self {
            models: stored_models,
            state_terms: stored_state_terms,
            input_terms: stored_input_terms,
            terminal,
            state_bounds: stored_state_bounds,
            input_bounds: stored_input_bounds,
            horizon,
            settings,
            primal: AdmmPrimal::default(),
            plan: None,
            status: RecedingStatus::Idle,
        })
    }
}

/// Drops the first control and repeats the last remaining input.
pub fn shift_controls<const NU: usize, const H: usize>(
    controls: &[ColVec<NU>; H],
    horizon: usize,
) -> [ColVec<NU>; H] {
    let mut shifted = [ColVec {
        data: [[0.0]; NU],
    }; H];
    if horizon == 0 || horizon > H {
        return shifted;
    }
    for step in 0..horizon.saturating_sub(1) {
        shifted[step] = controls[step + 1];
    }
    shifted[horizon - 1] = controls[horizon - 1];
    shifted
}

fn pack_controls<const NU: usize, const H: usize, const N: usize>(
    controls: &[ColVec<NU>; H],
    horizon: usize,
) -> ColVec<N> {
    let mut packed = ColVec {
        data: [[0.0]; N],
    };
    for (step, control) in controls[..horizon].iter().enumerate() {
        for (axis, [value]) in control.data.iter().enumerate() {
            packed.data[step * NU + axis] = [*value];
        }
    }
    packed
}

fn unpack_controls<const NU: usize, const H: usize, const N: usize>(
    packed: &ColVec<N>,
    horizon: usize,
) -> [ColVec<NU>; H] {
    let mut controls = [ColVec {
        data: [[0.0]; NU],
    }; H];
    for (step, control) in controls[..horizon].iter_mut().enumerate() {
        for (axis, value) in control.data.iter_mut().enumerate() {
            *value = packed.data[step * NU + axis];
        }
    }
    controls
}

impl<const NX: usize, const NU: usize, const H: usize, const N: usize, const M: usize>
    RecedingHorizon<NX, NU, H, N, M>
{
    fn condense(&self, state: &ColVec<NX>) -> Result<QpProblem<N, M>, RecedingError> {
        if state.data.iter().flatten().any(|value| !value.is_finite()) {
            return Err(RecedingError::NonFinite);
        }
        let map = PredictionMap::<NX, NU, H, N>::new(state, &self.models[..self.horizon])?;
        let cost = map.condense_cost(
            &self.state_terms[..self.horizon],
            &self.input_terms[..self.horizon],
            &self.terminal,
        )?;
        let bounds = map.condense_bounds::<M>(
            &self.state_bounds[..self.horizon],
            &self.input_bounds[..self.horizon],
        )?;
        Ok(QpProblem {
            h: cost.hessian,
            c: cost.linear,
            a: bounds.a,
            b: bounds.b,
            active_rows: bounds.active_rows,
        })
    }

    fn inequality_bounds(problem: &QpProblem<N, M>) -> AdmmBounds<M> {
        AdmmBounds {
            lower: ColVec {
                data: [[f64::NEG_INFINITY]; M],
            },
            upper: problem.b,
        }
    }

    fn zero_start() -> AdmmIterates<N, M> {
        AdmmIterates {
            x: ColVec { data: [[0.0]; N] },
            z: ColVec { data: [[0.0]; M] },
            u: ColVec { data: [[0.0]; M] },
        }
    }

    fn feasible(problem: &QpProblem<N, M>, primal: &ColVec<N>, tolerance: f64) -> Result<(), RecedingError> {
        for (row, coefficients) in problem.a.data[..problem.active_rows].iter().enumerate() {
            let value: f64 = coefficients
                .iter()
                .zip(&primal.data)
                .map(|(&coefficient, &[coordinate])| coefficient * coordinate)
                .sum();
            if !value.is_finite() {
                return Err(RecedingError::NonFinite);
            }
            if value - problem.b.data[row][0] > tolerance {
                return Err(RecedingError::Infeasible { row });
            }
        }
        Ok(())
    }

    fn solve_from(
        &mut self,
        state: &ColVec<NX>,
        initial: AdmmIterates<N, M>,
    ) -> Result<RecedingPlan<NU, H>, RecedingError> {
        match self.try_solve(state, initial) {
            Ok(plan) => Ok(plan),
            Err(error) => {
                self.plan = None;
                self.status = RecedingStatus::Failed(error);
                Err(error)
            }
        }
    }

    fn try_solve(
        &mut self,
        state: &ColVec<NX>,
        initial: AdmmIterates<N, M>,
    ) -> Result<RecedingPlan<NU, H>, RecedingError> {
        let problem = self.condense(state)?;
        let bounds = Self::inequality_bounds(&problem);
        let solution = self.primal.solve(
            &problem,
            &bounds,
            (self.settings.rho, self.settings.sigma),
            self.settings.tolerance,
            self.settings.max_iter,
            initial,
        )?;
        Self::feasible(&problem, &solution.iterates.x, self.settings.tolerance)?;
        let controls = unpack_controls::<NU, H, N>(&solution.iterates.x, self.horizon);
        let plan = RecedingPlan {
            first: controls[0],
            controls,
            iterations: solution.iterations,
        };
        self.plan = Some(plan);
        self.status = RecedingStatus::Solved {
            iterations: solution.iterations,
        };
        Ok(plan)
    }

    /// Solves from a zero ADMM start and stores the resulting plan.
    pub fn solve_cold(
        &mut self,
        state: &ColVec<NX>,
    ) -> Result<RecedingPlan<NU, H>, RecedingError> {
        self.solve_from(state, Self::zero_start())
    }

    fn warm_start(&self) -> AdmmIterates<N, M> {
        match self.plan {
            Some(plan) => {
                let shifted = shift_controls(&plan.controls, self.horizon);
                AdmmIterates {
                    x: pack_controls::<NU, H, N>(&shifted, self.horizon),
                    z: ColVec { data: [[0.0]; M] },
                    u: ColVec { data: [[0.0]; M] },
                }
            }
            None => Self::zero_start(),
        }
    }

    /// Shifted controls used as the next warm start, if a plan is retained.
    pub fn shifted_warm_start(&self) -> Option<[ColVec<NU>; H]> {
        self.plan
            .map(|plan| shift_controls(&plan.controls, self.horizon))
    }

    /// Advances one step from `state`, using the shifted plan when present.
    pub fn advance(
        &mut self,
        state: &ColVec<NX>,
    ) -> Result<ColVec<NU>, RecedingError> {
        let initial = self.warm_start();
        Ok(self.solve_from(state, initial)?.first)
    }
}
