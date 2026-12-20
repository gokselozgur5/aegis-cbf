#![forbid(unsafe_code)]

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
