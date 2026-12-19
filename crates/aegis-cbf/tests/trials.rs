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

fn sample(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    f64::from((*seed >> 32) as u32) / 4_294_967_296.0
}

fn trial_input(seed: &mut u64) -> (f64, f64) {
    (0.5 * sample(seed), -1.0 - sample(seed))
}

// With held control, the reference plant obeys x' = u - x.
fn rk4_step(state: f64, control: f64) -> [f64; 4] {
    let k1 = control - state;
    let second = state + 0.5 * DT * k1;
    let k2 = control - second;
    let third = state + 0.5 * DT * k2;
    let k3 = control - third;
    let fourth = state + DT * k3;
    let k4 = control - fourth;
    let next = state + DT / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
    [second, third, fourth, next]
}

#[test]
fn unfiltered_nominal_control_crosses_the_boundary() {
    let mut seed = SEED;
    let (initial, nominal) = trial_input(&mut seed);
    let mut state = initial;
    let mut minimum = initial;
    for _ in 0..STEPS {
        let states = rk4_step(state, nominal);
        for evaluated in states {
            assert!(evaluated.is_finite(), "seed={SEED:#x}, state={evaluated}");
            minimum = minimum.min(evaluated);
        }
        state = states[3];
    }
    assert!(
        minimum < MIN_H,
        "seed={SEED:#x}, initial={initial}, nominal={nominal}, minimum h={minimum}"
    );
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

#[test]
fn barrier_row_has_the_expected_sign_and_drift() {
    let row = first_order_row(&Plant, &Plant, &scalar(0.25), |h| 2.0 * h)
        .unwrap()
        .unwrap();
    assert_eq!(row.a.data, [[-1.0]]);
    assert_eq!(row.b, 0.25);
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

#[test]
fn filter_stops_motion_at_the_boundary() {
    let outcome = filter_step(&braking_filter(), 0.0, -1.5);
    let Ok(Some(FilterOutcome::Optimal(control))) = outcome else {
        panic!("initial=0, nominal=-1.5, expected an optimum, got {outcome:?}");
    };
    assert!(control.data[0][0].abs() <= 1e-7, "control={control:?}");
}

#[test]
fn filtered_trials_preserve_the_hard_barrier() {
    let filter = braking_filter();
    let mut seed = SEED;
    let mut minimum = f64::INFINITY;
    for trial in 0..500 {
        let (initial, nominal) = trial_input(&mut seed);
        let mut state = initial;
        minimum = minimum.min(state);
        assert!(
            state.is_finite() && state >= MIN_H,
            "seed={SEED:#x}, trial={trial}, initial={initial}, nominal={nominal}, minimum h={minimum}"
        );
        for step in 0..STEPS {
            let outcome = filter_step(&filter, state, nominal);
            let Ok(Some(FilterOutcome::Optimal(control))) = outcome else {
                panic!(
                    "seed={SEED:#x}, trial={trial}, step={step}, initial={initial},                      state={state}, nominal={nominal}, minimum h={minimum}, outcome={outcome:?}"
                );
            };
            let [[control]] = control.data;
            // The scalar QP projects the nominal input onto [-state, 3].
            assert!(
                (control + state).abs() <= 1e-7,
                "seed={SEED:#x}, trial={trial}, step={step}, initial={initial},                  state={state}, nominal={nominal}, control={control}, minimum h={minimum}"
            );
            let states = rk4_step(state, control);
            for (stage, evaluated) in states.into_iter().enumerate() {
                minimum = minimum.min(evaluated);
                assert!(
                    evaluated.is_finite() && evaluated >= MIN_H,
                    "seed={SEED:#x}, trial={trial}, step={step}, stage={stage}, initial={initial},                      state={state}, nominal={nominal}, control={control},                      evaluated state={evaluated}, minimum h={minimum}"
                );
            }
            state = states[3];
        }
    }
    eprintln!("seed={SEED:#x}, minimum h={minimum}");
}
