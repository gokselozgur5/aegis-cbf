//! Distance rule: the braking curve as a barrier on the commanded speed.

/// Assumptions, not measurements. A real machine has to replace them.
pub const REACTION_S: f64 = 0.2;
/// Distance the machine keeps to what it stops for.
pub const MARGIN_M: f64 = 0.3;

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
