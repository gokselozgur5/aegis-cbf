use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{
    iterative_lqr, DiscreteDynamics, IlqrError, IlqrLimits, IlqrStatus, QuadraticCost,
};

struct Cubic;

impl DiscreteDynamics<1, 1> for Cubic {
    fn step(&self, state: &ColVec<1>, control: &ColVec<1>) -> Result<ColVec<1>, IlqrError> {
        let x = state.data[0][0];
        let next = x + control.data[0][0] + 0.1 * x * x * x;
        if next.is_finite() {
            Ok(ColVec { data: [[next]] })
        } else {
            Err(IlqrError::NonFinite)
        }
    }

    fn jacobian(
        &self,
        state: &ColVec<1>,
        _control: &ColVec<1>,
    ) -> Result<(Mat<1, 1>, Mat<1, 1>), IlqrError> {
        let x = state.data[0][0];
        Ok((
            Mat {
                data: [[1.0 + 0.3 * x * x]],
            },
            Mat { data: [[1.0]] },
        ))
    }
}

fn scalar(value: f64) -> ColVec<1> {
    ColVec { data: [[value]] }
}

#[test]
fn cubic_jacobians_match_central_differences() {
    let model = Cubic;
    let state = scalar(0.7);
    let control = scalar(-0.2);
    let (a, b) = model.jacobian(&state, &control).unwrap();
    let h = 1e-6;
    let dx = (model.step(&scalar(0.7 + h), &control).unwrap().data[0][0]
        - model.step(&scalar(0.7 - h), &control).unwrap().data[0][0])
        / (2.0 * h);
    let du = (model.step(&state, &scalar(-0.2 + h)).unwrap().data[0][0]
        - model.step(&state, &scalar(-0.2 - h)).unwrap().data[0][0])
        / (2.0 * h);
    assert!((a.data[0][0] - dx).abs() < 1e-8, "{} != {dx}", a.data[0][0]);
    assert!((b.data[0][0] - du).abs() < 1e-8, "{} != {du}", b.data[0][0]);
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

fn rollout_cost(initial: f64, controls: &[f64]) -> f64 {
    let model = Cubic;
    let mut state = scalar(initial);
    let mut cost = 0.0;
    for &control in controls {
        let u = scalar(control);
        cost += state.data[0][0] * state.data[0][0] + 0.1 * control * control;
        state = model.step(&state, &u).unwrap();
    }
    cost + state.data[0][0] * state.data[0][0]
}

#[test]
fn iterative_lqr_decreases_cubic_rollout_cost() {
    let controls = [scalar(0.0), scalar(0.0), scalar(0.0)];
    let initial_cost = rollout_cost(1.0, &[0.0, 0.0, 0.0]);
    let solution = iterative_lqr::<_, 1, 1, 3>(
        &Cubic,
        &scalar(1.0),
        &controls,
        &tracking(),
        IlqrLimits {
            max_backward: 8,
            max_line_search: 8,
        },
    )
    .unwrap();
    let improved = [
        solution.controls[0].data[0][0],
        solution.controls[1].data[0][0],
        solution.controls[2].data[0][0],
    ];
    assert!(solution.cost < initial_cost);
    assert!((solution.cost - rollout_cost(1.0, &improved)).abs() < 1e-12);
}

#[test]
fn stops_at_the_backward_pass_limit_with_a_valid_trajectory() {
    let controls = [scalar(0.0), scalar(0.0), scalar(0.0)];
    let initial_cost = rollout_cost(1.0, &[0.0, 0.0, 0.0]);
    let solution = iterative_lqr::<_, 1, 1, 3>(
        &Cubic,
        &scalar(1.0),
        &controls,
        &tracking(),
        IlqrLimits {
            max_backward: 1,
            max_line_search: 8,
        },
    )
    .unwrap();
    assert_eq!(solution.iterations, 1);
    assert_eq!(solution.status, IlqrStatus::BackwardLimit);
    assert!(solution.cost <= initial_cost);
    let improved = [
        solution.controls[0].data[0][0],
        solution.controls[1].data[0][0],
        solution.controls[2].data[0][0],
    ];
    assert!((solution.cost - rollout_cost(1.0, &improved)).abs() < 1e-12);
}

#[test]
fn stops_at_the_line_search_limit_and_keeps_the_best_trajectory() {
    let controls = [scalar(0.0), scalar(0.0)];
    let solution = iterative_lqr::<_, 1, 1, 2>(
        &Cubic,
        &scalar(0.0),
        &controls,
        &tracking(),
        IlqrLimits {
            max_backward: 4,
            max_line_search: 3,
        },
    )
    .unwrap();
    assert_eq!(solution.status, IlqrStatus::LineSearchLimit);
    assert_eq!(solution.cost, 0.0);
    assert_eq!(solution.controls, [scalar(0.0), scalar(0.0)]);
    assert_eq!(solution.states, [scalar(0.0), scalar(0.0)]);
    assert!(solution.iterations >= 1);
}

#[test]
fn rejects_invalid_horizons_limits_and_nonfinite_inputs() {
    let limits = IlqrLimits {
        max_backward: 1,
        max_line_search: 1,
    };
    assert_eq!(
        iterative_lqr::<_, 1, 1, 1>(&Cubic, &scalar(0.0), &[], &tracking(), limits),
        Err(IlqrError::EmptyHorizon)
    );
    assert_eq!(
        iterative_lqr::<_, 1, 1, 1>(
            &Cubic,
            &scalar(0.0),
            &[scalar(0.0)],
            &tracking(),
            IlqrLimits {
                max_backward: 0,
                max_line_search: 1,
            },
        ),
        Err(IlqrError::InvalidLimit)
    );
    assert_eq!(
        iterative_lqr::<_, 1, 1, 1>(
            &Cubic,
            &scalar(f64::NAN),
            &[scalar(0.0)],
            &tracking(),
            limits
        ),
        Err(IlqrError::NonFinite)
    );
}
