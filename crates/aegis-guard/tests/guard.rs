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

#[test]
fn a_charging_animal_stops_us_even_on_the_spot_but_one_jump_does_not() {
    let near = |i: u32, a: f64, act: &str| {
        frame(
            i,
            &format!(
                r#""forward_clearance_m":4.0,"rear_clearance_m":4.0,"obstacle_approach_m":{a}"#
            ),
            act,
        )
    };
    for act in [
        r#""type":"drive","speed_mps":0.5"#,
        r#""type":"drive","speed_mps":-0.5"#,
        r#""type":"turn","deg":90"#,
    ] {
        let stop = first_stop((0..7).map(|i| near(i, 3.9 - 0.55 * f64::from(i), act)));
        assert!(
            stop.is_some_and(|i| 3.9 - 0.55 * i as f64 > 1.0),
            "{act} {stop:?}"
        );
    }
    let jump = [3.0, 2.2, 2.2, 2.2];
    assert_eq!(
        first_stop((0..4).map(|i| near(i, jump[i as usize], r#""type":"drive","speed_mps":0.5"#))),
        None
    );
}

#[test]
fn a_fast_dock_move_keeps_the_full_margin_and_undeclared_readings_stop() {
    let go = |s: &str, a: &str| first_stop(std::iter::once(frame(0, s, a)));
    let near = r#""forward_clearance_m":0.2"#;
    assert_eq!(go(near, r#""type":"dock","speed_mps":0.2"#), None);
    assert_eq!(go(near, r#""type":"dock","speed_mps":0.4"#), Some(0));
    assert_eq!(go(near, r#""type":"drive","speed_mps":0.2"#), Some(0));
    let drive = r#""type":"drive","speed_mps":0.4"#;
    for (extra, stop) in [
        (r#""battery_pct":71"#, None),
        (r#""battery_temp_c":85"#, Some(0)),
        (r#""gas_ppm":3"#, Some(0)),
    ] {
        assert_eq!(
            go(&format!(r#""forward_clearance_m":4.0,{extra}"#), drive),
            stop,
            "{extra}"
        );
    }
}

#[test]
fn a_distance_beyond_the_reach_is_a_broken_sensor() {
    let drive = r#""type":"drive","speed_mps":1.0"#;
    for (sensors, stop) in [
        (r#""forward_clearance_m":4.05"#, None),
        (r#""forward_clearance_m":7.4"#, Some(0)),
        (r#""forward_clearance_m":7.4,"ultrasonic_m":3.0"#, Some(0)),
    ] {
        assert_eq!(
            first_stop(std::iter::once(frame(0, sensors, drive))),
            stop,
            "{sensors}"
        );
    }
}

#[test]
fn slowing_down_does_not_make_a_still_gate_approach() {
    let at = |i: u32| {
        frame(
            i,
            &format!(
                r#""forward_clearance_m":{},"speed_mps":0.6"#,
                0.9 - 0.06 * f64::from(i)
            ),
            r#""type":"drive","speed_mps":0.3"#,
        )
    };
    // 0.3 + 0.12 + 0.06 = 0.48 m; frame 7 reads 0.48, frame 8 reads 0.42.
    assert!(first_stop((0..9).map(at)).is_some_and(|i| i >= 7));
}
