//! Offline first-order barrier for a simulated mower's forward speed.

use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::alpha::BarrierGain;
use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_cbf::lie::{first_order_row_with_gain, BarrierRow};
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;
use serde_json::{json, Value};

const REQUESTED_MPS: f64 = 0.5;
const SPEED_TOLERANCE: f64 = 1e-9;

struct Mower;

impl ControlAffineSystem<1, 1> for Mower {
    fn drift(&self, _: &ColVec<1>) -> ColVec<1> {
        scalar(0.0)
    }

    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 1> {
        scalar(-1.0)
    }
}

impl BarrierConstraint<1> for Mower {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        (state.data[0][0] - 0.5, scalar(1.0))
    }
}

fn scalar(value: f64) -> ColVec<1> {
    Mat { data: [[value]] }
}

fn speed_limit(state: &ColVec<1>) -> BarrierRow<1> {
    let gain = BarrierGain::linear(1.0).expect("positive barrier gain");
    first_order_row_with_gain(&Mower, &Mower, state, gain)
        .expect("finite model and state")
        .expect("nonzero control authority")
}

fn decision(distance_mm: u32) -> Value {
    let state = scalar(f64::from(distance_mm) / 1000.0);
    let row = speed_limit(&state);
    let problem = QpProblem::<1, 3> {
        h: scalar(1.0),
        c: scalar(-REQUESTED_MPS),
        a: Mat {
            data: [row.a.data[0], [0.0], [0.0]],
        },
        b: Mat {
            data: [[row.b], [0.0], [0.0]],
        },
        active_rows: 1,
    };
    let filter = BrakingFilter::new(scalar(0.0), scalar(1.0), scalar(0.0))
        .expect("valid actuator and braking speeds");
    let (status, filtered_mps) = match filter.filter(&state, problem, 64, 64) {
        FilterOutcome::Optimal(control) => ("optimal", control.data[0][0]),
        FilterOutcome::FallbackBraking { control, .. } => ("fallback", control.data[0][0]),
    };
    let allowed = status == "optimal" && (filtered_mps - REQUESTED_MPS).abs() <= SPEED_TOLERANCE;
    json!({
        "distance_mm": distance_mm,
        "requested_mps": REQUESTED_MPS,
        "filtered_mps": filtered_mps,
        "status": status,
        "allowed": allowed,
    })
}

fn main() -> Result<(), &'static str> {
    let mut args = std::env::args_os().skip(1);
    let distance_mm = args
        .next()
        .and_then(|arg| arg.to_str()?.parse::<u32>().ok())
        .filter(|_| args.next().is_none())
        .ok_or("usage: mower_guard <distance_mm>")?;
    println!("{}", decision(distance_mm));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::decision;

    #[test]
    fn allows_only_the_unchanged_requested_speed() {
        let cases = [
            (1800, 0.5, true),
            (1000, 0.5, true),
            (999, 0.499, false),
            (700, 0.2, false),
            (500, 0.0, false),
            (200, 0.0, false),
        ];

        for (distance_mm, expected_speed, allowed) in cases {
            let output = decision(distance_mm);
            let speed = output["filtered_mps"].as_f64().expect("numeric speed");
            assert!((speed - expected_speed).abs() < 1e-7, "{output}");
            assert_eq!(output["distance_mm"], distance_mm);
            assert_eq!(output["requested_mps"], 0.5);
            assert_eq!(output["allowed"], allowed);
        }
        assert_eq!(decision(1800)["status"], "optimal");
        assert_eq!(decision(700)["status"], "optimal");
        assert_eq!(decision(200)["status"], "fallback");
    }
}
