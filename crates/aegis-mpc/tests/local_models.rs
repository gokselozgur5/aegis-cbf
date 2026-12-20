use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{DiscreteDynamics, IlqrError};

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

fn scalar(value: f64) -> ColVec<1> {
    ColVec { data: [[value]] }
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
