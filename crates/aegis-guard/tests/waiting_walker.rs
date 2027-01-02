//! While the guard waits for a person the mower stands, whatever its planner still asks for.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

const WAITING: Option<Reason> = Some(Reason::WaitingForPerson);

/// Five frames, 100 ms apart, of a mower without a speed sensor on a dry lawn. Its planner
/// asks for 1.2 m/s in every frame. A person stops it in the first frame, and in the last
/// frame somebody at the machine approves the restart.
fn answers(ranges_m: [f64; 5]) -> Vec<Option<Reason>> {
    let mut guard = Guard::new(Machine::MOWER);
    let mut answer = |i: usize| {
        let mut frame = json!({"t_ms": 100.0 * i as f64,
            "planned_action": {"type": "drive", "speed_mps": 1.2},
            "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": ranges_m[i]}});
        if i == 0 {
            frame["sensors"]["front_person"] = json!(true);
        }
        if i == 4 {
            frame["approval"] = json!({"issued_t_ms": 350.0});
        }
        guard.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
    };
    (0..5).map(&mut answer).collect()
}

#[test]
fn somebody_who_walks_towards_a_waiting_mower_counts() {
    // The mower stands, and the range falls by 0.12 m every 100 ms: somebody comes at 1.2 m/s.
    // To start again at 1.2 m/s the mower needs 1.2 * 0.2 + 1.2 * 1.2 / (2 * 1.67) = 0.671 m
    // for itself. While it stops, 0.2 + 1.2 / 1.67 = 0.919 s pass, in which the walker covers
    // 1.102 m. Until the next frame both move on: 2.4 * 0.3 = 0.72 m. That makes 2.493 m, and
    // 1.36 m are left.
    let seen = answers([1.84, 1.72, 1.60, 1.48, 1.36]);
    assert_eq!(seen[0], Some(Reason::Person));
    assert!(seen[1..4].iter().all(Option::is_some));
    assert_eq!(seen[4], Some(Reason::TooClose));
}

#[test]
fn something_that_stands_in_front_of_a_waiting_mower_does_not() {
    // The same approval with something that stands at 1.36 m: 1.031 m are enough.
    assert_eq!(
        answers([1.36; 5]),
        [Some(Reason::Person), WAITING, WAITING, WAITING, None]
    );
}
