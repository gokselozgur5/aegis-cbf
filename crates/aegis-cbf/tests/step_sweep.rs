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
