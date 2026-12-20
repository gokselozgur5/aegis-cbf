use aegis_linalg::{ColVec, Mat};
use aegis_mpc::{iterative_lqr, DiscreteDynamics, IlqrError, IlqrLimits, QuadraticCost};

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
