//! Settings that can be true for no machine never let it go.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

/// The answer to a beep with nothing around.
fn answer(machine: Machine) -> Option<Reason> {
    let frame = json!({"t_ms": 0, "planned_action": {"type": "beep"}, "sensors": {}});
    Guard::new(machine)
        .decide(&read(&frame, &machine).unwrap())
        .err()
}

#[test]
fn every_limit_of_the_machine_has_to_be_a_positive_number() {
    let mower = Machine::MOWER;
    assert_eq!(answer(mower), None);
    let limits: [fn(&mut Machine) -> &mut f64; 7] = [
        |m| &mut m.top_speed_mps,
        |m| &mut m.reach_m,
        |m| &mut m.max_silence_ms,
        |m| &mut m.dry_brake_mps2,
        |m| &mut m.wet_brake_mps2,
        |m| &mut m.unknown_weather_brake_mps2,
        |m| &mut m.steepest_deg,
    ];
    for bad in [0.0, -1.0, f64::NAN] {
        for limit in limits {
            let mut machine = mower;
            *limit(&mut machine) = bad;
            assert_eq!(answer(machine), Some(Reason::BadSettings), "{machine:?}");
        }
    }
}
