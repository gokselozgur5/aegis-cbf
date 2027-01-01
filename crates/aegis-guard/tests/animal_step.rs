//! Something faster than a person counts up to the speed of a charging dog.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

/// The answers of a mower that plans 0.5 m/s on a dry lawn. Frames come every 100 ms, each
/// with the next forward range.
fn answers(ranges_m: &[f64]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let mut t_ms = -100.0;
    let mut answer = |range_m: &f64| {
        t_ms += 100.0;
        let frame = json!({"t_ms": t_ms, "planned_action": {"type": "drive", "speed_mps": 0.5},
            "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": range_m}});
        guard.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
    };
    ranges_m.iter().map(&mut answer).collect()
}

#[test]
fn something_that_comes_at_11_mps_after_a_sure_step_counts() {
    // The range falls by 0.44 m and then by 1.15 m. The mower takes 0.05 m of each step, so
    // the thing comes at 3.9 m/s and then at 11 m/s.
    // The mower alone travels 0.5 * 0.2 + 0.5 * 0.5 / (2 * 1.67) = 0.175 m, and 0.499 s pass
    // while it stops. Until the next frame, at most 0.3 s later, both move on.
    // At 3.9 m/s that is 0.175 + 1.948 + 4.4 * 0.3 = 3.443 m, so 3.56 m is far enough.
    // At 11 m/s it is 0.175 + 5.491 + 11.5 * 0.3 = 9.116 m, so 2.41 m is not. Without the
    // thing 2.41 m would be plenty.
    assert_eq!(
        answers(&[4.00, 3.56, 2.41]),
        [None, None, Some(Reason::TooClose)]
    );
}
