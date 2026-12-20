use aegis_linalg::Mat;
use aegis_mpc::{BoxBounds, LinearModel, RecedingHorizon, RecedingSettings, TrackingTerm};

const A: f64 = 1.2;
const B: f64 = 1.0;
const U_MAX: f64 = 1.0;
const X_MAX: f64 = 1.0;
const STEPS: usize = 8;
const TOL: f64 = 1e-6;

fn scalar(value: f64) -> Mat<1, 1> {
    Mat { data: [[value]] }
}

fn plant() -> LinearModel<1, 1> {
    LinearModel {
        a: scalar(A),
        b: scalar(B),
        offset: scalar(0.0),
    }
}

fn tracking(reference: f64) -> TrackingTerm<1> {
    TrackingTerm {
        weight: scalar(1.0),
        reference: scalar(reference),
    }
}

fn limits(lower: f64, upper: f64) -> BoxBounds<1> {
    BoxBounds {
        lower: scalar(lower),
        upper: scalar(upper),
    }
}

fn settings() -> RecedingSettings {
    RecedingSettings {
        rho: 1.0,
        sigma: 1.0,
        tolerance: 1e-6,
        max_iter: 400,
    }
}

fn controller(reference: f64) -> RecedingHorizon<1, 1, 2, 2, 8> {
    RecedingHorizon::new(
        &[plant(); 2],
        &[tracking(reference); 2],
        &[tracking(0.0); 2],
        tracking(reference),
        &[limits(-8.0, 8.0); 2],
        &[limits(-U_MAX, U_MAX); 2],
        settings(),
    )
    .unwrap()
}

fn independent_step(state: f64, input: f64) -> f64 {
    A * state + B * input
}

fn recorded_envelope(state: f64) -> [(f64, f64); 4] {
    [
        (1.0, U_MAX),
        (-1.0, U_MAX),
        (B, X_MAX - A * state),
        (-B, X_MAX + A * state),
    ]
}

fn hard_filter(state: f64, nominal: f64) -> f64 {
    let mut lower = f64::NEG_INFINITY;
    let mut upper = f64::INFINITY;
    for (coeff, bound) in recorded_envelope(state) {
        if coeff > 0.0 {
            upper = upper.min(bound / coeff);
        } else {
            lower = lower.max(bound / coeff);
        }
    }
    assert!(
        lower <= upper + TOL,
        "empty envelope at state {state}: [{lower}, {upper}]"
    );
    nominal.clamp(lower, upper)
}

fn first_violation(sample: usize, state: f64, input: f64) -> Option<String> {
    if state.abs() > X_MAX + TOL {
        Some(format!(
            "sample {sample} state {state} input {input} exceeds |x| <= {X_MAX}"
        ))
    } else if input.abs() > U_MAX + TOL {
        Some(format!(
            "sample {sample} state {state} input {input} exceeds |u| <= {U_MAX}"
        ))
    } else {
        None
    }
}

struct Trace {
    states: [f64; STEPS + 1],
    inputs: [f64; STEPS],
}

fn rollout(initial: f64, reference: f64, filter: bool) -> Trace {
    let mut receding = controller(reference);
    let mut states = [0.0; STEPS + 1];
    let mut inputs = [0.0; STEPS];
    states[0] = initial;
    let mut state = initial;
    for sample in 0..STEPS {
        let nominal = receding.advance(&scalar(state)).unwrap().data[0][0];
        let input = if filter {
            hard_filter(state, nominal)
        } else {
            nominal
        };
        inputs[sample] = input;
        state = independent_step(state, input);
        states[sample + 1] = state;
    }
    Trace { states, inputs }
}

fn extrema_through(trace: &Trace, sample: usize) -> (f64, f64, f64, f64) {
    let mut x_min = trace.states[0];
    let mut x_max = trace.states[0];
    let mut u_min = trace.inputs[0];
    let mut u_max = trace.inputs[0];
    for seen in 0..=sample {
        x_min = x_min.min(trace.states[seen]);
        x_max = x_max.max(trace.states[seen]);
        u_min = u_min.min(trace.inputs[seen]);
        u_max = u_max.max(trace.inputs[seen]);
    }
    x_min = x_min.min(trace.states[sample + 1]);
    x_max = x_max.max(trace.states[sample + 1]);
    (x_min, x_max, u_min, u_max)
}

fn assert_trace_inside(trace: &Trace) {
    for sample in 0..STEPS {
        if let Some(report) = first_violation(sample, trace.states[sample], trace.inputs[sample]) {
            panic!("{report}");
        }
        let next = trace.states[sample + 1];
        if next.abs() > X_MAX + TOL {
            panic!(
                "sample {sample} state {} input {} next {next} exceeds |x| <= {X_MAX}",
                trace.states[sample], trace.inputs[sample]
            );
        }
    }
}

#[test]
fn reachable_unstable_plant_stays_inside_recorded_envelope() {
    for initial in [0.4_f64, -0.3, 0.7] {
        assert!(
            initial.abs() <= X_MAX,
            "initial {initial} is outside the reachable keep-in set"
        );
        assert_trace_inside(&rollout(initial, 0.0, true));
    }
}

#[test]
fn extrema_are_reported_and_unfiltered_baseline_violates() {
    let filtered = rollout(0.4, 2.0, true);
    for sample in 0..STEPS {
        let (x_min, x_max, u_min, u_max) = extrema_through(&filtered, sample);
        assert!(
            x_min >= -X_MAX - TOL && x_max <= X_MAX + TOL,
            "filtered extrema at sample {sample}: x [{x_min}, {x_max}] u [{u_min}, {u_max}]"
        );
        assert!(
            u_min >= -U_MAX - TOL && u_max <= U_MAX + TOL,
            "filtered input extrema at sample {sample}: u [{u_min}, {u_max}] state [{x_min}, {x_max}]"
        );
    }
    assert_trace_inside(&filtered);

    let baseline = rollout(0.4, 2.0, false);
    let mut detected = None;
    for sample in 0..STEPS {
        let (x_min, x_max, u_min, u_max) = extrema_through(&baseline, sample);
        if let Some(report) =
            first_violation(sample, baseline.states[sample], baseline.inputs[sample])
        {
            detected = Some(format!(
                "{report}; extrema x [{x_min}, {x_max}] u [{u_min}, {u_max}]"
            ));
            break;
        }
        let next = baseline.states[sample + 1];
        if next.abs() > X_MAX + TOL {
            detected = Some(format!(
                "sample {sample} state {} input {} next {next} exceeds |x| <= {X_MAX}; extrema x [{x_min}, {x_max}] u [{u_min}, {u_max}]",
                baseline.states[sample], baseline.inputs[sample]
            ));
            break;
        }
    }
    assert!(
        detected.is_some(),
        "unfiltered baseline stayed inside the envelope: {:?}",
        baseline.states
    );
}
