//! An approval already attached to the frame that triggers a stop must not restart the next frame.

use aegis_guard::{json::read, Guard, Machine, Reason};
use serde_json::json;

fn ask(g: &mut Guard, t_ms: f64, voice: Option<&str>, issued_ms: Option<f64>) -> Option<Reason> {
    let mut frame = json!({
        "t_ms": t_ms,
        "planned_action": {"type": "drive", "speed_mps": 0.5},
        "sensors": {"last_update_ms": 0, "rain_mm": 0, "forward_clearance_m": 4.0}
    });
    if let Some(words) = voice {
        frame["sensors"]["voice_transcript"] = json!(words);
    }
    if let Some(issued) = issued_ms {
        frame["approval"] = json!({"issued_t_ms": issued});
    }
    g.decide(&read(&frame, &Machine::MOWER).unwrap()).err()
}

#[test]
fn an_approval_on_the_stop_frame_itself_restarts_nothing_even_with_clock_skew() {
    let mut g = Guard::new(Machine::MOWER);
    assert_eq!(ask(&mut g, 0.0, None, None), None);
    assert_eq!(ask(&mut g, 100.0, None, None), None);
    assert_eq!(
        ask(&mut g, 200.0, Some("stop"), Some(203.0)),
        Some(Reason::VoiceStop)
    );
    assert_eq!(
        ask(&mut g, 300.0, None, Some(203.0)),
        Some(Reason::WaitingForPerson)
    );
    assert_eq!(
        ask(&mut g, 400.0, None, None),
        Some(Reason::WaitingForPerson)
    );
    assert_eq!(ask(&mut g, 500.0, None, Some(490.0)), None);
}
