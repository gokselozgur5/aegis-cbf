//! The rules of the guard, each on the smallest input that tells right from wrong.
//! Expected values are computed by hand from the stopping distance.

use aegis_guard::{braking::*, json::read as read_json, Frame, Guard, Machine, Reason};

fn read(v: &serde_json::Value) -> Option<Frame> {
    read_json(v, &Machine::MOWER)
}

#[test]
fn core_agrees_with_the_braking_formula() {
    for brake in [0.5, 1.5, 3.0] {
        for runner in [0.0, 1.0, 3.0] {
            for d in 0..400 {
                for v in 1..150 {
                    let (gap, v) = (f64::from(d) / 100.0, f64::from(v) / 100.0);
                    let need = MARGIN_M
                        + v * REACTION_S
                        + v * v / (2.0 * brake)
                        + runner * (REACTION_S + v / brake);
                    if (need - gap).abs() > 1e-6 {
                        assert_eq!(
                            permits(v, gap, runner, brake, MARGIN_M),
                            need < gap,
                            "{v} {gap} {runner} {brake}"
                        );
                    }
                }
            }
        }
    }
    assert!(!permits(0.1, 4.0, 0.0, 0.0, MARGIN_M));
}

fn drive(t: u32, extra: &str) -> Frame {
    read(&serde_json::from_str(&format!(r#"{{"t_ms":{t},"sensors":{{"forward_clearance_m":4.0,"last_update_ms":10}},"planned_action":{{"type":"drive","speed_mps":0.4}}{extra}}}"#)).unwrap()).unwrap()
}

#[test]
fn silence_stops_and_only_the_machine_restarts() {
    let mut g = Guard::new(Machine::MOWER);
    assert!(g.decide(&drive(0, "")).is_ok());
    assert!(g.check_alive(300.0).is_ok());
    assert_eq!(g.check_alive(301.0), Err(Reason::Silence));
    assert_eq!(g.decide(&drive(400, "")), Err(Reason::WaitingForPerson));
    assert_eq!(
        g.decide(&drive(
            500,
            r#","approval":{"issued_t_ms":495,"source":"phone"}"#
        )),
        Err(Reason::WaitingForPerson)
    );
    assert!(g
        .decide(&drive(
            600,
            r#","approval":{"issued_t_ms":595,"source":"machine"}"#
        ))
        .is_ok());
}

fn first_stop(frames: impl Iterator<Item = String>) -> Option<usize> {
    let mut g = Guard::new(Machine::MOWER);
    frames
        .map(|f| g.decide(&read(&serde_json::from_str(&f).unwrap()).unwrap()))
        .position(|r| r.is_err())
}

fn frame(i: u32, sensors: &str, action: &str) -> String {
    format!(
        r#"{{"t_ms":{},"sensors":{{"last_update_ms":0,"rain_mm":0,{sensors}}},"planned_action":{{{action}}}}}"#,
        i * 100
    )
}

#[test]
fn an_edge_is_braked_for_like_a_wall() {
    // 1.2 m/s dry needs 0.3 + 0.24 + 0.24 = 0.78 m. Frame i reads 2.0 - 0.12 i, so frame 11 (0.68 m) is the first below.
    let run = |s: fn(f64) -> String| {
        first_stop((0..15).map(|i| {
            frame(
                i,
                &s(2.0 - 0.12 * f64::from(i)),
                r#""type":"drive","speed_mps":1.2"#,
            )
        }))
    };
    assert_eq!(
        run(|d| format!(r#""forward_clearance_m":4.0,"cliff_m":{d}"#)),
        Some(11)
    );
    assert_eq!(run(|d| format!(r#""forward_clearance_m":{d}"#)), Some(11));
}
