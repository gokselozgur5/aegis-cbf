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
