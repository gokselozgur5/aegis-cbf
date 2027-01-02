//! The mower keeps driving until the next frame arrives, so the stop has to come in time for it.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

/// The answers of a mower that drives at a measured 1.5 m/s towards a wall on a dry lawn.
/// Every frame is a time in milliseconds and the range to the wall at that time.
fn answers(frames: &[(f64, f64)]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let mut answer = |&(t_ms, range_m): &(f64, f64)| {
        let frame = json!({"t_ms": t_ms, "planned_action": {"type": "drive", "speed_mps": 1.5},
            "sensors": {"last_update_ms": 0, "rain_mm": 0, "speed_mps": 1.5,
                "forward_clearance_m": range_m}});
        guard.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
    };
    frames.iter().map(&mut answer).collect()
}

#[test]
fn slow_frames_stop_the_mower_while_it_can_still_stop() {
    // From 1.5 m/s the mower travels 1.5 * 0.2 + 1.5 * 1.5 / (2 * 1.67) = 0.974 m until it
    // stands. Frames 290 ms apart find the wall 1.5 * 0.29 = 0.435 m closer each time.
    // After 1.28 m the next frame comes at 0.845 m, which is less than 0.974 m: too late.
    // So the frame at 1.28 m has to be the stop.
    assert_eq!(
        answers(&[(0.0, 2.15), (290.0, 1.715), (580.0, 1.28)]),
        [None, None, Some(Reason::TooClose)]
    );
}

#[test]
fn fast_frames_count_the_longest_silence_too() {
    // Frames 100 ms apart, but the next one may take 300 ms and find the wall 0.45 m closer.
    // So the mower needs 0.974 + 0.45 = 1.424 m: 1.43 m is enough and 1.28 m is not.
    assert_eq!(
        answers(&[(0.0, 1.58), (100.0, 1.43), (200.0, 1.28), (300.0, 1.13)]),
        [None, None, Some(Reason::TooClose), Some(Reason::TooClose)]
    );
}

#[test]
fn the_first_long_gap_is_covered() {
    // Three frames 100 ms apart, and the fourth comes 290 ms later at 1.28 - 0.435 = 0.845 m.
    // From there the 0.974 m to stand no longer fit, so the frame at 1.28 m has to be the stop.
    let seen = answers(&[(0.0, 1.58), (100.0, 1.43), (200.0, 1.28), (490.0, 0.845)]);
    assert_eq!(seen[..3], [None, None, Some(Reason::TooClose)]);
}
