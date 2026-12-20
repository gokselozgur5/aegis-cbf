use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{iterative_lqr, DiscreteDynamics, IlqrError, IlqrLimits, QuadraticCost};
use std::cell::RefCell;

struct Cubic;

impl DiscreteDynamics<1, 1> for Cubic {
    fn step(&self, state: &ColVec<1>, control: &ColVec<1>) -> Result<ColVec<1>, IlqrError> {
        let x = state.data[0][0];
        let u = control.data[0][0];
        let next = x + u + 0.1 * x * x * x + 0.05 * u * u;
        if next.is_finite() {
            Ok(scalar(next))
        } else {
            Err(IlqrError::NonFinite)
        }
    }

    fn jacobian(
        &self,
        state: &ColVec<1>,
        control: &ColVec<1>,
    ) -> Result<(Mat<1, 1>, Mat<1, 1>), IlqrError> {
        let x = state.data[0][0];
        let u = control.data[0][0];
        Ok((
            Mat {
                data: [[1.0 + 0.3 * x * x]],
            },
            Mat {
                data: [[1.0 + 0.1 * u]],
            },
        ))
    }
}

#[derive(Clone, Copy)]
struct Sample {
    state: f64,
    control: f64,
    a: f64,
    b: f64,
}

struct Probe {
    samples: RefCell<[Sample; 8]>,
    count: RefCell<usize>,
}

impl DiscreteDynamics<1, 1> for Probe {
    fn step(&self, state: &ColVec<1>, control: &ColVec<1>) -> Result<ColVec<1>, IlqrError> {
        Cubic.step(state, control)
    }

    fn jacobian(
        &self,
        state: &ColVec<1>,
        control: &ColVec<1>,
    ) -> Result<(Mat<1, 1>, Mat<1, 1>), IlqrError> {
        let (a, b) = Cubic.jacobian(state, control)?;
        let mut count = self.count.borrow_mut();
        assert!(*count < 8);
        self.samples.borrow_mut()[*count] = Sample {
            state: state.data[0][0],
            control: control.data[0][0],
            a: a.data[0][0],
            b: b.data[0][0],
        };
        *count += 1;
        Ok((a, b))
    }
}

fn scalar(value: f64) -> ColVec<1> {
    ColVec { data: [[value]] }
}

fn tracking() -> QuadraticCost<1, 1> {
    QuadraticCost {
        q: Mat { data: [[1.0]] },
        r: Mat { data: [[0.1]] },
        terminal: Mat { data: [[1.0]] },
        state_ref: scalar(0.0),
        control_ref: scalar(0.0),
    }
}

fn independent_step(state: f64, control: f64) -> f64 {
    state + control + 0.1 * state * state * state + 0.05 * control * control
}

fn independent_rollout(initial: f64, controls: [f64; 2]) -> [f64; 3] {
    let mut states = [0.0; 3];
    states[0] = initial;
    states[1] = independent_step(states[0], controls[0]);
    states[2] = independent_step(states[1], controls[1]);
    states
}

fn central_state(state: f64, control: f64) -> f64 {
    let h = 1e-6;
    (independent_step(state + h, control) - independent_step(state - h, control)) / (2.0 * h)
}

fn central_input(state: f64, control: f64) -> f64 {
    let h = 1e-6;
    (independent_step(state, control + h) - independent_step(state, control - h)) / (2.0 * h)
}

#[test]
fn rollout_jacobians_match_differences_at_early_and_late_stages() {
    let controls = [0.4, -0.3];
    let states = independent_rollout(1.0, controls);
    for stage in [0, 1] {
        let (a, b) = Cubic
            .jacobian(&scalar(states[stage]), &scalar(controls[stage]))
            .unwrap();
        let dx = central_state(states[stage], controls[stage]);
        let du = central_input(states[stage], controls[stage]);
        assert!((a.data[0][0] - dx).abs() < 1e-8, "{} != {dx}", a.data[0][0]);
        assert!((b.data[0][0] - du).abs() < 1e-8, "{} != {du}", b.data[0][0]);
    }
}

#[test]
fn initial_linearization_misses_late_stage_differences() {
    let controls = [0.4, -0.3];
    let states = independent_rollout(1.0, controls);
    let (a0, b0) = Cubic
        .jacobian(&scalar(states[0]), &scalar(controls[0]))
        .unwrap();
    let dx = central_state(states[1], controls[1]);
    let du = central_input(states[1], controls[1]);
    assert!(
        (a0.data[0][0] - dx).abs() > 1e-3,
        "{} ~= {dx}",
        a0.data[0][0]
    );
    assert!(
        (b0.data[0][0] - du).abs() > 1e-3,
        "{} ~= {du}",
        b0.data[0][0]
    );
}

#[test]
fn tracking_linearizes_after_the_operating_point_moves() {
    let probe = Probe {
        samples: RefCell::new(
            [Sample {
                state: 0.0,
                control: 0.0,
                a: 0.0,
                b: 0.0,
            }; 8],
        ),
        count: RefCell::new(0),
    };
    iterative_lqr::<_, 1, 1, 2>(
        &probe,
        &scalar(1.0),
        &[scalar(0.4), scalar(-0.3)],
        &tracking(),
        IlqrLimits {
            max_backward: 1,
            max_line_search: 4,
        },
    )
    .unwrap();
    let count = *probe.count.borrow();
    let seen = probe.samples.borrow();
    assert!((2..=8).contains(&count));
    let controls = [0.4, -0.3];
    let states = independent_rollout(1.0, controls);
    assert!(seen[..count].iter().any(|sample| {
        (sample.state - states[0]).abs() < 1e-12 && (sample.control - controls[0]).abs() < 1e-12
    }));
    let late = seen[..count]
        .iter()
        .find(|sample| {
            (sample.state - states[1]).abs() < 1e-12 && (sample.control - controls[1]).abs() < 1e-12
        })
        .unwrap();
    let (a0, b0) = Cubic
        .jacobian(&scalar(states[0]), &scalar(controls[0]))
        .unwrap();
    assert!(
        (late.a - a0.data[0][0]).abs() > 1e-3,
        "{} ~= {}",
        late.a,
        a0.data[0][0]
    );
    assert!(
        (late.b - b0.data[0][0]).abs() > 1e-3,
        "{} ~= {}",
        late.b,
        b0.data[0][0]
    );
    for sample in &seen[..count] {
        let dx = central_state(sample.state, sample.control);
        let du = central_input(sample.state, sample.control);
        assert!((sample.a - dx).abs() < 1e-8, "{} != {dx}", sample.a);
        assert!((sample.b - du).abs() < 1e-8, "{} != {du}", sample.b);
    }
}
