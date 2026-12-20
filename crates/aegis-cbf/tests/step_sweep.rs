#![forbid(unsafe_code)]

use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_cbf::lie::{first_order_row, LieError};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

const DT: f64 = 1e-3;
const STEPS: usize = 1_000;
const MIN_H: f64 = -1e-5;
const SEED: u64 = 0x5eed;
const NESTS: [usize; 3] = [1, 2, 4];
const MATCH_TOL: f64 = 1e-12;

struct Sweep {
    min_numeric: f64,
    min_analytic: f64,
    max_error: f64,
}

fn sample(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    f64::from((*seed >> 32) as u32) / 4_294_967_296.0
}

fn trial_input(seed: &mut u64) -> (f64, f64) {
    (0.5 * sample(seed), -1.0 - sample(seed))
}

// Independent closed form of x' = u - x with held u.
fn analytic_step(state: f64, control: f64, dt: f64) -> f64 {
    control + (state - control) * (-dt).exp()
}

fn rk4_endpoint(state: f64, control: f64, dt: f64) -> f64 {
    let k1 = control - state;
    let second = state + 0.5 * dt * k1;
    let k2 = control - second;
    let third = state + 0.5 * dt * k2;
    let k3 = control - third;
    let fourth = state + dt * k3;
    let k4 = control - fourth;
    state + dt / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4)
}

fn replay_history(initial: f64, history: &[f64], nest: usize) -> Sweep {
    assert!((1..=4).contains(&nest) && history.len() <= STEPS);
    let dt = DT / nest as f64;
    let mut numeric = initial;
    let mut analytic = initial;
    let mut sweep = Sweep {
        min_numeric: initial,
        min_analytic: initial,
        max_error: 0.0,
    };
    for &control in history {
        for sub in 0..nest {
            assert!(sub < 4);
            numeric = rk4_endpoint(numeric, control, dt);
            analytic = analytic_step(analytic, control, dt);
            assert!(numeric.is_finite() && analytic.is_finite());
            sweep.min_numeric = sweep.min_numeric.min(numeric);
            sweep.min_analytic = sweep.min_analytic.min(analytic);
            sweep.max_error = sweep.max_error.max((numeric - analytic).abs());
        }
    }
    sweep
}

#[test]
fn analytic_unfiltered_flow_crosses_the_boundary() {
    let mut seed = SEED;
    let (initial, nominal) = trial_input(&mut seed);
    let mut state = initial;
    let mut minimum = initial;
    for _ in 0..STEPS {
        state = analytic_step(state, nominal, DT);
        assert!(state.is_finite(), "seed={SEED:#x}, state={state}");
        minimum = minimum.min(state);
    }
    assert!(
        minimum < MIN_H,
        "seed={SEED:#x}, initial={initial}, nominal={nominal}, minimum h={minimum}"
    );
}

#[test]
fn rk4_endpoint_matches_analytic_flow_on_one_step() {
    let mut seed = SEED;
    let (initial, nominal) = trial_input(&mut seed);
    let numeric = rk4_endpoint(initial, nominal, DT);
    let analytic = analytic_step(initial, nominal, DT);
    let error = (numeric - analytic).abs();
    assert!(
        numeric.is_finite() && analytic.is_finite() && error <= 1e-12,
        "seed={SEED:#x}, initial={initial}, nominal={nominal}, numeric={numeric}, analytic={analytic}, error={error}"
    );
}

#[test]
fn unfiltered_history_matches_the_analytic_margin() {
    let mut seed = SEED;
    let (initial, nominal) = trial_input(&mut seed);
    let history = [nominal; STEPS];
    for nest in NESTS {
        let sweep = replay_history(initial, &history, nest);
        let margin_error = (sweep.min_numeric - sweep.min_analytic).abs();
        eprintln!(
            "seed={SEED:#x}, nest={nest}, min analytic margin={}, max discretization error={}",
            sweep.min_analytic, sweep.max_error
        );
        assert!(
            sweep.max_error <= MATCH_TOL && margin_error <= MATCH_TOL,
            "seed={SEED:#x}, initial={initial}, nominal={nominal}, nest={nest}, min numeric={}, min analytic={}, max error={}, margin error={margin_error}",
            sweep.min_numeric,
            sweep.min_analytic,
            sweep.max_error
        );
    }
}

struct Plant;

impl ControlAffineSystem<1, 1> for Plant {
    fn drift(&self, state: &ColVec<1>) -> ColVec<1> {
        scalar(-state.data[0][0])
    }

    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 1> {
        scalar(1.0)
    }
}

impl BarrierConstraint<1> for Plant {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        (state.data[0][0], scalar(1.0))
    }
}

fn scalar(value: f64) -> ColVec<1> {
    Mat { data: [[value]] }
}

fn filter_step(
    filter: &BrakingFilter<1>,
    state: f64,
    nominal: f64,
) -> Result<Option<FilterOutcome<1>>, LieError> {
    let state = scalar(state);
    let Some(row) = first_order_row(&Plant, &Plant, &state, |h| 2.0 * h)? else {
        return Ok(None);
    };
    let problem = QpProblem {
        h: scalar(1.0),
        c: scalar(-nominal),
        a: Mat {
            data: [row.a.data[0], [0.0], [0.0]],
        },
        b: Mat {
            data: [[row.b], [0.0], [0.0]],
        },
        active_rows: 1,
    };
    Ok(Some(filter.filter(&state, problem, 8, 16)))
}

fn braking_filter() -> BrakingFilter<1> {
    BrakingFilter::new(scalar(-3.0), scalar(3.0), scalar(0.0)).unwrap()
}

fn record_filtered(initial: f64, nominal: f64) -> [f64; STEPS] {
    let filter = braking_filter();
    let mut history = [0.0; STEPS];
    let mut state = initial;
    for (step, slot) in history.iter_mut().enumerate() {
        let outcome = filter_step(&filter, state, nominal);
        let Ok(Some(FilterOutcome::Optimal(control))) = outcome else {
            panic!("seed={SEED:#x}, step={step}, state={state}, outcome={outcome:?}");
        };
        *slot = control.data[0][0];
        state = rk4_endpoint(state, *slot, DT);
    }
    history
}

fn persistent_violation(initial: f64, history: &[f64]) -> bool {
    let mut flags = [false; 3];
    for (index, nest) in NESTS.into_iter().enumerate() {
        let sweep = replay_history(initial, history, nest);
        flags[index] = sweep.min_analytic < MIN_H;
        assert!(
            sweep.min_analytic < MIN_H || sweep.min_numeric >= MIN_H,
            "seed={SEED:#x}, nest={nest}, min numeric={}, min analytic={}",
            sweep.min_numeric,
            sweep.min_analytic
        );
    }
    assert!(flags[0] == flags[1] && flags[1] == flags[2]);
    flags[0]
}

#[test]
fn plant_barrier_is_the_scalar_state() {
    let (value, gradient) = Plant.value_and_gradient(&scalar(0.25));
    assert_eq!(value, 0.25);
    assert_eq!(gradient.data, [[1.0]]);
    assert_eq!(Plant.drift(&scalar(0.25)).data, [[-0.25]]);
    assert_eq!(Plant.actuation(&scalar(0.25)).data, [[1.0]]);
}

#[test]
fn filter_stops_motion_at_the_boundary() {
    let outcome = filter_step(&braking_filter(), 0.0, -1.5);
    let Ok(Some(FilterOutcome::Optimal(control))) = outcome else {
        panic!("initial=0, nominal=-1.5, expected an optimum, got {outcome:?}");
    };
    assert!(control.data[0][0].abs() <= 1e-7, "control={control:?}");
}

#[test]
fn records_the_filtered_input_history() {
    let mut seed = SEED;
    let (initial, nominal) = trial_input(&mut seed);
    let history = record_filtered(initial, nominal);
    assert!(
        history.iter().all(|control| control.is_finite()),
        "seed={SEED:#x}, initial={initial}, nominal={nominal}"
    );
    assert!(
        (history[0] + initial).abs() <= 1e-7,
        "seed={SEED:#x}, initial={initial}, nominal={nominal}, first control={}",
        history[0]
    );
}

#[test]
fn filtered_history_replays_at_three_nested_steps() {
    let mut seed = SEED;
    let (initial, nominal) = trial_input(&mut seed);
    let history = record_filtered(initial, nominal);
    for nest in NESTS {
        let sweep = replay_history(initial, &history, nest);
        let margin_error = (sweep.min_numeric - sweep.min_analytic).abs();
        eprintln!(
            "seed={SEED:#x}, filtered nest={nest}, min analytic margin={}, max discretization error={}",
            sweep.min_analytic, sweep.max_error
        );
        assert!(
            sweep.min_analytic >= MIN_H && sweep.max_error <= MATCH_TOL && margin_error <= MATCH_TOL,
            "seed={SEED:#x}, initial={initial}, nominal={nominal}, nest={nest}, min numeric={}, min analytic={}, max error={}, margin error={margin_error}",
            sweep.min_numeric,
            sweep.min_analytic,
            sweep.max_error
        );
    }
}

#[test]
fn persistent_violations_do_not_depend_on_step_size() {
    let mut seed = SEED;
    let (initial, nominal) = trial_input(&mut seed);
    let unfiltered = [nominal; STEPS];
    let filtered = record_filtered(initial, nominal);
    assert!(
        persistent_violation(initial, &unfiltered),
        "seed={SEED:#x}, initial={initial}, nominal={nominal}, expected a persistent violation"
    );
    assert!(
        !persistent_violation(initial, &filtered),
        "seed={SEED:#x}, initial={initial}, nominal={nominal}, filtered history stayed safe"
    );
}
