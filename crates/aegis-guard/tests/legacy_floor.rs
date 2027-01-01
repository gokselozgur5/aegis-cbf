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
fn a_fresher_reading_in_front_of_a_held_mower_keeps_the_closing_speed_of_the_frames() {
    // 0.26 m in one frame of 100 ms. The mower stands, so none of it is its own speed.
    let seen = answers(&[
        r#"{"t_ms":0,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.76,"front_person":true},"planned_action":{"type":"drive","speed_mps":1.5}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":100,"rain_mm":0,"forward_clearance_m":3.76,"front_person":false},"planned_action":{"type":"drive","speed_mps":1.5}}"#,
        r#"{"t_ms":200,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.5,"front_person":false},"planned_action":{"type":"drive","speed_mps":1.5},"approval":{"issued_t_ms":200}}"#,
    ]);
    assert_eq!(seen[2], Some(Reason::TooClose));
}

#[test]
fn a_sure_step_and_then_a_faster_one_count_whatever_the_age_of_the_readings() {
    // By frame times 2 m/s and then 6 m/s on top of our own 1 m/s.
    let seen = answers(&[
        r#"{"t_ms":0,"sensors":{"last_update_ms":100,"rain_mm":0,"forward_clearance_m":3.9,"speed_mps":1.0},"planned_action":{"type":"drive","speed_mps":1.0}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.6,"speed_mps":1.0},"planned_action":{"type":"drive","speed_mps":1.0}}"#,
        r#"{"t_ms":200,"sensors":{"last_update_ms":50,"rain_mm":0,"forward_clearance_m":2.9,"speed_mps":1.0},"planned_action":{"type":"drive","speed_mps":1.0}}"#,
    ]);
    assert_eq!(seen, [None, None, Some(Reason::TooClose)]);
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

#[test]
fn a_fresh_reading_after_a_pause_keeps_the_full_frozen_distance() {
    let mut g = Guard::new(Machine::UNNAMED);
    let lines = [
        r#"{"t_ms":5,"sensors":{"last_update_ms":10,"rain_mm":1.5,"forward_clearance_m":1.7},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
        r#"{"t_ms":105,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":1.65},"planned_action":{"type":"dock"}}"#,
        r#"{"t_ms":1105,"sensors":{"last_update_ms":100,"rain_mm":0,"forward_clearance_m":1.65},"planned_action":{"type":"drive","speed_mps":0.5}}"#,
    ];
    let frame = |l: &&str| read(&serde_json::from_str(l).unwrap(), &Machine::UNNAMED).unwrap();
    let seen: Vec<_> = lines.iter().map(|l| g.decide(&frame(l)).err()).collect();
    assert_eq!(seen, [None, None, Some(Reason::FrozenRange)]);
}

#[test]
fn coasting_without_a_rear_range_after_reversing_still_stops() {
    let seen = answers(&[
        r#"{"t_ms":0,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.98,"estop_pressed":false,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":1.0}}"#,
        r#"{"t_ms":100,"sensors":{"last_update_ms":0,"rain_mm":0,"forward_clearance_m":3.28,"estop_pressed":false,"estop_reset_valid":false},"planned_action":{"type":"drive","speed_mps":-0.3}}"#,
        r#"{"t_ms":150,"sensors":{"last_update_ms":50,"rain_mm":0,"forward_clearance_m":3.18,"estop_pressed":false,"estop_reset_valid":true},"planned_action":{"type":"beep"}}"#,
    ]);
    assert_eq!(seen[2], Some(Reason::NoRange));
}
