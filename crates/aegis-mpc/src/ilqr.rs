use aegis_linalg::{ldlt, AegisError, ColVec, Mat};

/// Discrete nonlinear dynamics with analytic Jacobians.
pub trait DiscreteDynamics<const NX: usize, const NU: usize> {
    /// Evaluates `x_next = f(x, u)`.
    fn step(&self, state: &ColVec<NX>, control: &ColVec<NU>) -> Result<ColVec<NX>, IlqrError>;

    /// Returns `(df/dx, df/du)` at the given state and control.
    fn jacobian(
        &self,
        state: &ColVec<NX>,
        control: &ColVec<NU>,
    ) -> Result<(Mat<NX, NX>, Mat<NX, NU>), IlqrError>;
}

/// Quadratic tracking weights for iterative LQR.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadraticCost<const NX: usize, const NU: usize> {
    pub q: Mat<NX, NX>,
    pub r: Mat<NU, NU>,
    pub terminal: Mat<NX, NX>,
    pub state_ref: ColVec<NX>,
    pub control_ref: ColVec<NU>,
}

/// Caps on backward passes and line-search trials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IlqrLimits {
    pub max_backward: usize,
    pub max_line_search: usize,
}

/// Why a bounded iterative solve stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IlqrStatus {
    BackwardLimit,
    LineSearchLimit,
}

/// Best valid trajectory retained by a bounded solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IlqrSolution<const NX: usize, const NU: usize, const H: usize> {
    pub states: [ColVec<NX>; H],
    pub controls: [ColVec<NU>; H],
    pub cost: f64,
    pub iterations: usize,
    pub status: IlqrStatus,
}

/// Failure before a valid trajectory can be retained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IlqrError {
    ZeroDimension,
    EmptyHorizon,
    CapacityExceeded,
    InvalidLimit,
    NonFinite,
    AsymmetricWeight,
    Numerical(AegisError),
}

fn finite_mat<const R: usize, const C: usize>(matrix: &Mat<R, C>) -> Result<(), IlqrError> {
    if matrix.data.iter().flatten().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(IlqrError::NonFinite)
    }
}

fn validate_weight<const N: usize>(weight: &Mat<N, N>) -> Result<(), IlqrError> {
    finite_mat(weight)?;
    let transpose = weight.transpose().map_err(|_| IlqrError::NonFinite)?;
    if *weight != transpose {
        return Err(IlqrError::AsymmetricWeight);
    }
    Ok(())
}

fn quadratic<const N: usize>(delta: &ColVec<N>, weight: &Mat<N, N>) -> Result<f64, IlqrError> {
    let weighted = weight.matmul(delta).map_err(|_| IlqrError::NonFinite)?;
    let mut value = 0.0;
    for ([left], [right]) in delta.data.iter().zip(weighted.data) {
        value += left * right;
    }
    if value.is_finite() {
        Ok(value)
    } else {
        Err(IlqrError::NonFinite)
    }
}

fn residual<const N: usize>(
    value: &ColVec<N>,
    reference: &ColVec<N>,
) -> Result<ColVec<N>, IlqrError> {
    let mut delta = *value;
    for ([entry], [target]) in delta.data.iter_mut().zip(reference.data) {
        *entry -= target;
        if !entry.is_finite() {
            return Err(IlqrError::NonFinite);
        }
    }
    Ok(delta)
}

fn zero_vec<const N: usize>() -> ColVec<N> {
    ColVec { data: [[0.0]; N] }
}

fn stage_cost<const NX: usize, const NU: usize>(
    cost: &QuadraticCost<NX, NU>,
    state: &ColVec<NX>,
    control: &ColVec<NU>,
) -> Result<f64, IlqrError> {
    let state_term = quadratic(&residual(state, &cost.state_ref)?, &cost.q)?;
    let control_term = quadratic(&residual(control, &cost.control_ref)?, &cost.r)?;
    let value = state_term + control_term;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(IlqrError::NonFinite)
    }
}

fn terminal_cost<const NX: usize, const NU: usize>(
    cost: &QuadraticCost<NX, NU>,
    state: &ColVec<NX>,
) -> Result<f64, IlqrError> {
    quadratic(&residual(state, &cost.state_ref)?, &cost.terminal)
}

fn rollout<M, const NX: usize, const NU: usize, const H: usize>(
    model: &M,
    initial: &ColVec<NX>,
    controls: &[ColVec<NU>],
    cost: &QuadraticCost<NX, NU>,
) -> Result<([ColVec<NX>; H], f64), IlqrError>
where
    M: DiscreteDynamics<NX, NU>,
{
    let mut states = [zero_vec(); H];
    let mut state = *initial;
    let mut total = 0.0;
    for (step, control) in controls.iter().enumerate() {
        total += stage_cost(cost, &state, control)?;
        state = model.step(&state, control)?;
        finite_mat(&state)?;
        states[step] = state;
    }
    total += terminal_cost(cost, &state)?;
    if total.is_finite() {
        Ok((states, total))
    } else {
        Err(IlqrError::NonFinite)
    }
}

fn add_vec<const N: usize>(left: ColVec<N>, right: &ColVec<N>) -> Result<ColVec<N>, IlqrError> {
    let mut sum = left;
    for ([value], [delta]) in sum.data.iter_mut().zip(right.data) {
        *value += delta;
        if !value.is_finite() {
            return Err(IlqrError::NonFinite);
        }
    }
    Ok(sum)
}

fn scale_vec<const N: usize>(vector: &ColVec<N>, scale: f64) -> Result<ColVec<N>, IlqrError> {
    let mut scaled = *vector;
    for [value] in &mut scaled.data {
        *value *= scale;
        if !value.is_finite() {
            return Err(IlqrError::NonFinite);
        }
    }
    Ok(scaled)
}

fn add_mat<const R: usize, const C: usize>(
    left: &Mat<R, C>,
    right: &Mat<R, C>,
) -> Result<Mat<R, C>, IlqrError> {
    let mut sum = *left;
    for (row, other) in sum.data.iter_mut().zip(right.data) {
        for (value, delta) in row.iter_mut().zip(other) {
            *value += delta;
            if !value.is_finite() {
                return Err(IlqrError::NonFinite);
            }
        }
    }
    Ok(sum)
}

fn symmetrize<const N: usize>(matrix: &mut Mat<N, N>) {
    for row in 0..N {
        for column in 0..row {
            let value = 0.5 * (matrix.data[row][column] + matrix.data[column][row]);
            matrix.data[row][column] = value;
            matrix.data[column][row] = value;
        }
    }
}

fn twice<const R: usize, const C: usize>(matrix: &Mat<R, C>) -> Result<Mat<R, C>, IlqrError> {
    let mut doubled = *matrix;
    for value in doubled.data.iter_mut().flatten() {
        *value *= 2.0;
        if !value.is_finite() {
            return Err(IlqrError::NonFinite);
        }
    }
    Ok(doubled)
}

fn stage_derivatives<const NX: usize, const NU: usize>(
    cost: &QuadraticCost<NX, NU>,
    state: &ColVec<NX>,
    control: &ColVec<NU>,
) -> Result<(ColVec<NX>, ColVec<NU>, Mat<NX, NX>, Mat<NU, NU>), IlqrError> {
    let lx = cost
        .q
        .matmul(&residual(state, &cost.state_ref)?)
        .map_err(|_| IlqrError::NonFinite)?;
    let lu = cost
        .r
        .matmul(&residual(control, &cost.control_ref)?)
        .map_err(|_| IlqrError::NonFinite)?;
    Ok((
        scale_vec(&lx, 2.0)?,
        scale_vec(&lu, 2.0)?,
        twice(&cost.q)?,
        twice(&cost.r)?,
    ))
}

fn terminal_derivatives<const NX: usize, const NU: usize>(
    cost: &QuadraticCost<NX, NU>,
    state: &ColVec<NX>,
) -> Result<(ColVec<NX>, Mat<NX, NX>), IlqrError> {
    let vx = cost
        .terminal
        .matmul(&residual(state, &cost.state_ref)?)
        .map_err(|_| IlqrError::NonFinite)?;
    Ok((scale_vec(&vx, 2.0)?, twice(&cost.terminal)?))
}

struct ActionValue<const NX: usize, const NU: usize> {
    qx: ColVec<NX>,
    qu: ColVec<NU>,
    qxx: Mat<NX, NX>,
    quu: Mat<NU, NU>,
    qux: Mat<NU, NX>,
}

fn map_num(error: AegisError) -> IlqrError {
    match error {
        AegisError::NonFiniteInput => IlqrError::NonFinite,
        other => IlqrError::Numerical(other),
    }
}

fn expand_action<const NX: usize, const NU: usize>(
    derivatives: (ColVec<NX>, ColVec<NU>, Mat<NX, NX>, Mat<NU, NU>),
    jacobian: (Mat<NX, NX>, Mat<NX, NU>),
    vx: &ColVec<NX>,
    vxx: &Mat<NX, NX>,
) -> Result<ActionValue<NX, NU>, IlqrError> {
    let (lx, lu, lxx, luu) = derivatives;
    let (a, b) = jacobian;
    let at = a.transpose().map_err(map_num)?;
    let bt = b.transpose().map_err(map_num)?;
    let qx = add_vec(lx, &at.matmul(vx).map_err(map_num)?)?;
    let qu = add_vec(lu, &bt.matmul(vx).map_err(map_num)?)?;
    let vxx_a = vxx.matmul(&a).map_err(map_num)?;
    let vxx_b = vxx.matmul(&b).map_err(map_num)?;
    let mut qxx = add_mat(&lxx, &at.matmul(&vxx_a).map_err(map_num)?)?;
    let mut quu = add_mat(&luu, &bt.matmul(&vxx_b).map_err(map_num)?)?;
    let qux = bt.matmul(&vxx_a).map_err(map_num)?;
    symmetrize(&mut qxx);
    symmetrize(&mut quu);
    Ok(ActionValue {
        qx,
        qu,
        qxx,
        quu,
        qux,
    })
}

fn damp_control<const NU: usize>(quu: &Mat<NU, NU>, mu: f64) -> Result<Mat<NU, NU>, IlqrError> {
    let mut damped = *quu;
    for (index, row) in damped.data.iter_mut().enumerate() {
        row[index] += mu;
        if !row[index].is_finite() {
            return Err(IlqrError::NonFinite);
        }
    }
    Ok(damped)
}

fn solve_gains<const NX: usize, const NU: usize>(
    action: &ActionValue<NX, NU>,
    mu: f64,
) -> Result<(ColVec<NU>, Mat<NU, NX>, Mat<NU, NU>), IlqrError> {
    let quu = damp_control(&action.quu, mu)?;
    let factor = ldlt(&quu).map_err(map_num)?;
    let feedforward = scale_vec(&factor.solve(&action.qu).map_err(map_num)?, -1.0)?;
    let mut gain = Mat {
        data: [[0.0; NX]; NU],
    };
    for column in 0..NX {
        let rhs = ColVec {
            data: action.qux.data.map(|row| [row[column]]),
        };
        let solved = scale_vec(&factor.solve(&rhs).map_err(map_num)?, -1.0)?;
        for (row, [value]) in gain.data.iter_mut().zip(solved.data) {
            row[column] = value;
        }
    }
    Ok((feedforward, gain, quu))
}

fn update_value<const NX: usize, const NU: usize>(
    action: &ActionValue<NX, NU>,
    feedforward: &ColVec<NU>,
    gain: &Mat<NU, NX>,
    quu: &Mat<NU, NU>,
) -> Result<(ColVec<NX>, Mat<NX, NX>), IlqrError> {
    let kt = gain.transpose().map_err(map_num)?;
    let qux_t = action.qux.transpose().map_err(map_num)?;
    let vx = add_vec(
        add_vec(
            add_vec(action.qx, &kt.matmul(&action.qu).map_err(map_num)?)?,
            &qux_t.matmul(feedforward).map_err(map_num)?,
        )?,
        &kt.matmul(&quu.matmul(feedforward).map_err(map_num)?)
            .map_err(map_num)?,
    )?;
    let mut vxx = add_mat(
        &add_mat(&action.qxx, &kt.matmul(&action.qux).map_err(map_num)?)?,
        &qux_t.matmul(gain).map_err(map_num)?,
    )?;
    vxx = add_mat(
        &vxx,
        &kt.matmul(&quu.matmul(gain).map_err(map_num)?)
            .map_err(map_num)?,
    )?;
    symmetrize(&mut vxx);
    finite_mat(&vx)?;
    finite_mat(&vxx)?;
    Ok((vx, vxx))
}

fn zero_gain<const NX: usize, const NU: usize>() -> Mat<NU, NX> {
    Mat {
        data: [[0.0; NX]; NU],
    }
}

fn stage_state<const NX: usize, const H: usize>(
    initial: &ColVec<NX>,
    states: &[ColVec<NX>; H],
    step: usize,
) -> ColVec<NX> {
    if step == 0 {
        *initial
    } else {
        states[step - 1]
    }
}

fn backward_pass<M, const NX: usize, const NU: usize, const H: usize>(
    model: &M,
    initial: &ColVec<NX>,
    states: &[ColVec<NX>; H],
    controls: &[ColVec<NU>],
    cost: &QuadraticCost<NX, NU>,
) -> Result<([ColVec<NU>; H], [Mat<NU, NX>; H]), IlqrError>
where
    M: DiscreteDynamics<NX, NU>,
{
    let horizon = controls.len();
    let terminal = stage_state(initial, states, horizon);
    let (mut vx, mut vxx) = terminal_derivatives(cost, &terminal)?;
    let mut feedforward = [zero_vec(); H];
    let mut gains = [zero_gain(); H];
    for step in (0..horizon).rev() {
        let state = stage_state(initial, states, step);
        let control = &controls[step];
        let action = expand_action(
            stage_derivatives(cost, &state, control)?,
            model.jacobian(&state, control)?,
            &vx,
            &vxx,
        )?;
        let mut solved = None;
        let mut mu = 0.0;
        for _ in 0..8 {
            match solve_gains(&action, mu) {
                Ok(result) => {
                    solved = Some(result);
                    break;
                }
                Err(IlqrError::Numerical(AegisError::NotPositiveDefinite)) => {
                    mu = if mu == 0.0 { 1e-6 } else { mu * 10.0 };
                }
                Err(error) => return Err(error),
            }
        }
        let failed = IlqrError::Numerical(AegisError::NotPositiveDefinite);
        let (k, gain, quu) = solved.ok_or(failed)?;
        (vx, vxx) = update_value(&action, &k, &gain, &quu)?;
        feedforward[step] = k;
        gains[step] = gain;
    }
    Ok((feedforward, gains))
}

fn forward_pass<M, const NX: usize, const NU: usize, const H: usize>(
    model: &M,
    initial: &ColVec<NX>,
    states: &[ColVec<NX>; H],
    controls: &[ColVec<NU>],
    feedforward: &[ColVec<NU>; H],
    gains: &[Mat<NU, NX>; H],
    alpha: f64,
) -> Result<[ColVec<NU>; H], IlqrError>
where
    M: DiscreteDynamics<NX, NU>,
{
    let mut next_controls = [zero_vec(); H];
    let mut state = *initial;
    for (step, nominal) in controls.iter().enumerate() {
        let dx = residual(&state, &stage_state(initial, states, step))?;
        let correction = add_vec(
            scale_vec(&feedforward[step], alpha)?,
            &gains[step].matmul(&dx).map_err(map_num)?,
        )?;
        let control = add_vec(*nominal, &correction)?;
        next_controls[step] = control;
        state = model.step(&state, &control)?;
        finite_mat(&state)?;
    }
    Ok(next_controls)
}

struct Search<'a, const NX: usize, const NU: usize, const H: usize> {
    initial: &'a ColVec<NX>,
    states: &'a [ColVec<NX>; H],
    controls: &'a [ColVec<NU>],
    cost: &'a QuadraticCost<NX, NU>,
}

type LineSearchStep<const NX: usize, const NU: usize, const H: usize> =
    ([ColVec<NU>; H], [ColVec<NX>; H], f64);

fn line_search<M, const NX: usize, const NU: usize, const H: usize>(
    model: &M,
    search: &Search<'_, NX, NU, H>,
    feedforward: &[ColVec<NU>; H],
    gains: &[Mat<NU, NX>; H],
    current: f64,
    trials: usize,
) -> Result<Option<LineSearchStep<NX, NU, H>>, IlqrError>
where
    M: DiscreteDynamics<NX, NU>,
{
    let mut alpha = 1.0;
    for _ in 0..trials {
        let candidate = forward_pass(
            model,
            search.initial,
            search.states,
            search.controls,
            feedforward,
            gains,
            alpha,
        );
        if let Ok(candidate) = candidate {
            let horizon = search.controls.len();
            if let Ok((next_states, next_cost)) =
                rollout(model, search.initial, &candidate[..horizon], search.cost)
            {
                if next_cost < current {
                    return Ok(Some((candidate, next_states, next_cost)));
                }
            }
        }
        alpha *= 0.5;
        if !alpha.is_finite() || alpha == 0.0 {
            break;
        }
    }
    Ok(None)
}

fn pack_controls<const NU: usize, const H: usize>(controls: &[ColVec<NU>]) -> [ColVec<NU>; H] {
    let mut packed = [zero_vec(); H];
    packed[..controls.len()].copy_from_slice(controls);
    packed
}

fn validate_inputs<const NX: usize, const NU: usize, const H: usize>(
    initial: &ColVec<NX>,
    controls: &[ColVec<NU>],
    cost: &QuadraticCost<NX, NU>,
    limits: IlqrLimits,
) -> Result<(), IlqrError> {
    if NX == 0 || NU == 0 {
        return Err(IlqrError::ZeroDimension);
    }
    if controls.is_empty() {
        return Err(IlqrError::EmptyHorizon);
    }
    if controls.len() > H {
        return Err(IlqrError::CapacityExceeded);
    }
    if limits.max_backward == 0 || limits.max_line_search == 0 {
        return Err(IlqrError::InvalidLimit);
    }
    finite_mat(initial)?;
    finite_mat(&cost.state_ref)?;
    finite_mat(&cost.control_ref)?;
    for control in controls {
        finite_mat(control)?;
    }
    validate_weight(&cost.q)?;
    validate_weight(&cost.r)?;
    validate_weight(&cost.terminal)
}

fn improve_once<M, const NX: usize, const NU: usize, const H: usize>(
    model: &M,
    initial: &ColVec<NX>,
    states: &[ColVec<NX>; H],
    controls: &[ColVec<NU>],
    cost: &QuadraticCost<NX, NU>,
    current: f64,
    trials: usize,
) -> Result<Option<LineSearchStep<NX, NU, H>>, IlqrError>
where
    M: DiscreteDynamics<NX, NU>,
{
    let (feedforward, gains) = backward_pass(model, initial, states, controls, cost)?;
    let search = Search {
        initial,
        states,
        controls,
        cost,
    };
    line_search(model, &search, &feedforward, &gains, current, trials)
}

pub fn iterative_lqr<M, const NX: usize, const NU: usize, const H: usize>(
    model: &M,
    initial: &ColVec<NX>,
    controls: &[ColVec<NU>],
    cost: &QuadraticCost<NX, NU>,
    limits: IlqrLimits,
) -> Result<IlqrSolution<NX, NU, H>, IlqrError>
where
    M: DiscreteDynamics<NX, NU>,
{
    validate_inputs::<NX, NU, H>(initial, controls, cost, limits)?;
    let mut packed = pack_controls(controls);
    let horizon = controls.len();
    let (mut states, mut current) = rollout(model, initial, &packed[..horizon], cost)?;
    let mut best = (packed, states, current);
    let (mut status, mut iterations) = (IlqrStatus::BackwardLimit, 0);
    while iterations < limits.max_backward {
        iterations += 1;
        match improve_once(
            model,
            initial,
            &states,
            &packed[..horizon],
            cost,
            current,
            limits.max_line_search,
        )? {
            Some((next_u, next_x, next_cost)) => {
                packed = next_u;
                states = next_x;
                current = next_cost;
                best = (packed, states, current);
            }
            None => {
                status = IlqrStatus::LineSearchLimit;
                break;
            }
        }
    }
    Ok(IlqrSolution {
        controls: best.0,
        states: best.1,
        cost: best.2,
        iterations,
        status,
    })
}
