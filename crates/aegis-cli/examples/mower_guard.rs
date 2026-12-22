//! Offline first-order barrier for a simulated mower's forward speed.

use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::alpha::BarrierGain;
use aegis_cbf::lie::{first_order_row_with_gain, BarrierRow};
use aegis_linalg::{ColVec, Mat};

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

fn main() -> Result<(), &'static str> {
    let mut args = std::env::args_os().skip(1);
    let distance_mm = args
        .next()
        .and_then(|arg| arg.to_str()?.parse::<u32>().ok())
        .filter(|_| args.next().is_none())
        .ok_or("usage: mower_guard <distance_mm>")?;
    let state = scalar(f64::from(distance_mm) / 1000.0);
    println!("{}", speed_limit(&state).b);
    Ok(())
}
