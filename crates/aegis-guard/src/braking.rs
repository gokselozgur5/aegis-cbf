//! Distance rule: the braking curve as a barrier on the commanded speed, solved by the CBF core.
use aegis_cbf::affine::{BarrierConstraint, ControlAffineSystem};
use aegis_cbf::alpha::BarrierGain;
use aegis_cbf::fallback::{BrakingFilter, FilterOutcome};
use aegis_cbf::lie::first_order_row_with_gain;
use aegis_linalg::{ColVec, Mat};
use aegis_qp::QpProblem;

/// Assumptions, not measurements. A real machine has to replace them.
pub const REACTION_S: f64 = 0.2;
/// Distance the machine keeps to what it stops for.
pub const MARGIN_M: f64 = 0.3;

/// The distance to the obstacle as the state: it shrinks at the commanded speed, and the
/// barrier is the distance left before the margin.
struct Gap;

fn scalar(x: f64) -> ColVec<1> {
    Mat { data: [[x]] }
}

impl ControlAffineSystem<1, 1> for Gap {
    fn drift(&self, _: &ColVec<1>) -> ColVec<1> {
        scalar(0.0)
    }
    fn actuation(&self, _: &ColVec<1>) -> Mat<1, 1> {
        scalar(-1.0)
    }
}

impl BarrierConstraint<1> for Gap {
    fn value_and_gradient(&self, state: &ColVec<1>) -> (f64, ColVec<1>) {
        (state.data[0][0], scalar(1.0))
    }
}

/// Newton's method, because `f64::sqrt` needs `std`.
fn sqrt(x: f64) -> f64 {
    let mut root = if x > 1.0 { x } else { 1.0 };
    for _ in 0..60 {
        root = 0.5 * (root + x / root);
    }
    root
}

/// Highest speed from which the machine still stops before the margin, for an obstacle at `gap_m`
/// that comes closer at `closing_mps` by its own motion. Zero when there is none.
pub fn speed_bound(gap_m: f64, closing_mps: f64, brake_mps2: f64, margin_m: f64) -> f64 {
    let free = gap_m - margin_m - closing_mps * REACTION_S;
    if !(free > 0.0 && brake_mps2 > 0.0) {
        return 0.0;
    }
    let lag = REACTION_S + closing_mps / brake_mps2;
    brake_mps2 * (sqrt(lag * lag + 2.0 * free / brake_mps2) - lag)
}

/// The speed the CBF filter returns for a requested `speed`, when `clearance` is left and the
/// barrier lets the speed be at most `bound`.
fn filtered(speed: f64, clearance: f64, bound: f64) -> Option<f64> {
    let h = scalar(clearance);
    let gain = BarrierGain::linear(bound / h.data[0][0]).ok()?;
    let row = first_order_row_with_gain(&Gap, &Gap, &h, gain).ok()??;
    let qp = QpProblem::<1, 3> {
        h: scalar(1.0),
        c: scalar(-speed),
        a: Mat {
            data: [row.a.data[0], [0.0], [0.0]],
        },
        b: Mat {
            data: [[row.b], [0.0], [0.0]],
        },
        active_rows: 1,
    };
    let filter = BrakingFilter::new(scalar(0.0), scalar(2.0 * speed), scalar(0.0)).ok()?;
    match filter.filter(&h, qp, 64, 64) {
        FilterOutcome::Optimal(u) => Some(u.data[0][0]),
        _ => None,
    }
}

/// True when the CBF filter leaves the requested speed unchanged.
pub fn permits(speed: f64, gap_m: f64, closing_mps: f64, brake_mps2: f64, margin_m: f64) -> bool {
    if speed == 0.0 {
        // Standing still, only what comes closer can use up the margin.
        return closing_mps == 0.0 || gap_m - margin_m > closing_mps * REACTION_S;
    }
    let bound = speed_bound(gap_m, closing_mps, brake_mps2, margin_m);
    if bound.is_nan() || bound <= 0.0 {
        return false;
    }
    let tolerance = 1e-9 * if speed > 1.0 { speed } else { 1.0 };
    filtered(speed, gap_m - margin_m, bound).is_some_and(|v| (v - speed).abs() <= tolerance)
}

const G: f64 = 9.81;
/// Less braking than this left on a slope is too little. One degree of error in the slope
/// reading is worth 0.17, so about half of the reserve is left then.
pub(crate) const LEAST_MPS2: f64 = 0.3;

/// What a slope down leaves of the braking on level ground.
pub(crate) fn left_on_slope(level_mps2: f64, downhill_deg: f64) -> f64 {
    left_on_tilt(level_mps2, downhill_deg, downhill_deg)
}

/// Braking left along the path when the ground leans by `tilt_deg` in all.
pub(crate) fn left_on_tilt(level_mps2: f64, downhill_deg: f64, tilt_deg: f64) -> f64 {
    let down = downhill_deg * core::f64::consts::PI / 180.0;
    let lean = downhill_deg.max(tilt_deg.abs()) * core::f64::consts::PI / 180.0;
    // Downhill and lateral lean reduce wheel normal force, and downhill weight pulls forward.
    level_mps2 * (1.0 - lean * lean / 2.0) - G * down
}
