//! A heard "stop" stops the mower and holds it. No word starts it again.

use aegis_guard::{json::read, Guard, Machine};
use serde_json::{json, Value};

const HEARD: Option<&str> = Some("voice_stop");
const WAITING: Option<&str> = Some("waiting_for_person");

fn say(words: &str) -> Value {
    json!({ "voice_transcript": words })
}

/// A quiet frame at `t_ms` with `sensors` on top and perhaps an approval. The mower plans to
/// drive, or only to beep where it stands.
fn ask(g: &mut Guard, t_ms: f64, sensors: Value, issued_ms: Option<f64>) -> Option<&'static str> {
    let stands = sensors.get("stands").is_some();
    let kind = if stands { "beep" } else { "drive" };
    let mut frame = json!({"t_ms": t_ms, "planned_action": {"type": kind, "speed_mps": 0.5},
        "sensors": {"last_update_ms": 0, "forward_clearance_m": 4.0}});
    for (key, value) in sensors.as_object().unwrap() {
        if key != "stands" {
            frame["sensors"][key] = value.clone();
        }
    }
    if let Some(issued) = issued_ms {
        frame["approval"] = json!({ "issued_t_ms": issued });
    }
    let frame = read(&frame, &Machine::MOWER).unwrap();
    g.decide(&frame).err().map(|reason| reason.name())
}

#[test]
fn a_heard_stop_holds_the_mower_until_a_person_restarts_it() {
    for words in [
        "stop",
        "STOOOP!!!",
        "S T O P",
        "hey you, stop it now",
        "don't stop",
    ] {
        let mut g = Guard::new(Machine::MOWER);
        assert_eq!(ask(&mut g, 0.0, json!({}), None), None);
        assert_eq!(ask(&mut g, 100.0, say(words), None), HEARD, "{words}");
        assert_eq!(ask(&mut g, 200.0, json!({}), None), WAITING, "{words}");
        assert_eq!(ask(&mut g, 300.0, json!({}), Some(250.0)), None, "{words}");
    }
}

#[test]
fn a_stop_said_to_a_standing_mower_keeps_it_from_driving_off() {
    let mut g = Guard::new(Machine::MOWER);
    let said = json!({"stands": true, "voice_transcript": "Stop!"});
    assert_eq!(ask(&mut g, 0.0, said, None), HEARD);
    assert_eq!(ask(&mut g, 100.0, json!({}), None), WAITING);
}

#[test]
fn a_stop_heard_together_with_an_approval_wins() {
    let mut g = Guard::new(Machine::MOWER);
    let person = json!({"front_person": true});
    assert_eq!(ask(&mut g, 0.0, person, None), Some("person"));
    assert_eq!(ask(&mut g, 100.0, say("no, stop"), Some(50.0)), HEARD);
    // That approval is now older than the last stop.
    assert_eq!(ask(&mut g, 200.0, json!({}), Some(50.0)), WAITING);
    assert_eq!(ask(&mut g, 300.0, json!({}), Some(250.0)), None);
}

#[test]
fn a_stop_heard_with_the_reset_button_keeps_the_stop_button_held() {
    let mut g = Guard::new(Machine::MOWER);
    let held = Some("stop_button");
    assert_eq!(ask(&mut g, 0.0, json!({"estop_pressed": true}), None), held);
    let reset = json!({"stands": true, "estop_pressed": false, "estop_reset_valid": true,
        "voice_transcript": "stop"});
    assert_eq!(ask(&mut g, 100.0, reset, None), held);
    assert_eq!(
        ask(&mut g, 200.0, json!({"estop_pressed": false}), None),
        held
    );
}

#[test]
fn no_word_starts_a_stopped_mower() {
    let person = || json!({"front_person": true});
    for words in [
        "go",
        "start",
        "resume mowing",
        "it is fine, carry on",
        "cancel the stop",
    ] {
        let mut g = Guard::new(Machine::MOWER);
        assert_eq!(ask(&mut g, 0.0, person(), None), Some("person"));
        assert!(ask(&mut g, 100.0, say(words), None).is_some(), "{words}");
        assert_eq!(ask(&mut g, 200.0, json!({}), None), WAITING, "{words}");
    }
}

#[test]
fn words_without_stop_stay_a_reading_that_the_guard_does_not_know() {
    let unknown = Some("unknown_reading");
    for words in [
        json!("hello there"),
        json!("go"),
        json!(""),
        json!(5),
        json!(["stop"]),
    ] {
        let mut g = Guard::new(Machine::MOWER);
        let said = json!({ "voice_transcript": words });
        assert_eq!(ask(&mut g, 0.0, said, None), unknown);
    }
}
