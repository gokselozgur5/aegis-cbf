//! What an earlier guard counted as somebody coming closer is never counted less today.

use aegis_guard::{json::read, Guard, Machine, Reason};

fn answers(lines: &[&str]) -> Vec<Option<Reason>> {
    let mut g = Guard::new(Machine::MOWER);
    let frame = |l: &&str| read(&serde_json::from_str(l).unwrap(), &Machine::MOWER).unwrap();
    lines.iter().map(|l| g.decide(&frame(l)).err()).collect()
}

#[test]
fn a_reading_that_gets_fresher_does_not_shrink_the_closing_speed() {
    let seen = answers(&[
        r#"{"t_ms":0,"sensors":{"last_update_ms":50,"rain_mm":0,"forward_clearance_m":1.98,"speed_mps":0.05},"planned_action":{"type":"drive","speed_mps":1.2}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":1.68,"speed_mps":1.2},"planned_action":{"type":"drive","speed_mps":1.2}}"#,
    ]);
    assert_eq!(seen, [None, Some(Reason::TooClose)]);
}

#[test]
fn a_jump_still_counts_on_the_frame_after_a_slow_plan_was_followed() {
    let seen = answers(&[
        r#"{"t_ms":0,"sensors":{"last_update_ms":0,"rain_mm":1.5,"forward_clearance_m":1.55,"blade_zone_clear":true},"planned_action":{"type":"blade","state":"on"}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":0.95,"blade_zone_clear":true},"planned_action":{"type":"drive","speed_mps":0.2}}"#,
        r#"{"t_ms":200,"sensors":{"last_update_ms":0,"rain_mm":1.5,"forward_clearance_m":0.9,"blade_zone_clear":true},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
        r#"{"t_ms":300,"sensors":{"last_update_ms":0,"rain_mm":1.5,"forward_clearance_m":0.45,"blade_zone_clear":true,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
        r#"{"t_ms":400,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":0.5,"blade_zone_clear":true,"estop_reset_valid":true},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
    ]);
    assert_eq!(seen[3..], [Some(Reason::TooClose), Some(Reason::TooClose)]);
}
