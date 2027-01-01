//! Somebody who runs faster from one frame to the next is still somebody who runs.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

/// The answers of a mower that plans `plan_mps` on a dry lawn. Frames come every 100 ms, each
/// with the next forward range.
fn answers(plan_mps: f64, ranges_m: &[f64]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let mut t_ms = -100.0;
    let mut answer = |range_m: &f64| {
        t_ms += 100.0;
        let frame = json!({"t_ms": t_ms, "planned_action": {"type": "drive", "speed_mps": plan_mps},
            "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": range_m}});
        guard.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
    };
    ranges_m.iter().map(&mut answer).collect()
}

#[test]
fn a_runner_who_gets_faster_than_4_mps_between_two_frames_still_counts() {
    // The range falls by 0.41 m and then by 0.43 m. The mower takes 0.02 m of each step, so
    // the runner comes at 3.9 m/s and then at 4.1 m/s.
    // The mower alone travels 0.2 * 0.2 + 0.2 * 0.2 / (2 * 1.67) = 0.052 m, and 0.2 + 0.2 / 1.67
    // = 0.320 s pass while it stops. Until the next frame, at most 0.3 s later, both move on.
    // At 3.9 m/s that is 0.052 + 3.9 * 0.320 + 4.1 * 0.3 = 2.529 m, at 4.1 m/s it is
    // 0.052 + 4.1 * 0.320 + 4.3 * 0.3 = 2.653 m.
    // At 3.05 m the first is far enough. At 2.62 m the second is not, and a runner counted
    // as only 4.0 m/s (2.591 m) would wrongly be.
    assert_eq!(
        answers(0.2, &[3.46, 3.05, 2.62]),
        [None, None, Some(Reason::TooClose)]
    );
}

#[test]
fn something_that_stands_at_the_same_ranges_does_not_stop_the_mower() {
    // The range falls by the 0.05 m the mower drives in 100 ms: nothing comes closer.
    assert_eq!(answers(0.5, &[2.60, 2.55, 2.50]), [None; 3]);
}

#[test]
fn one_jump_after_a_range_that_stood_is_still_no_runner() {
    // 0.85 m in 100 ms after a step that only the mower made: one reading that jumps.
    assert_eq!(answers(0.5, &[3.40, 3.35, 2.50]), [None; 3]);
}
