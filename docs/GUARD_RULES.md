# The rules of the guard

This is the complete list of what makes the guard say `stop`. Search here before you add a rule: by the reason, by the reading, or by the value.

Each rule is one sentence in [EARS](https://alistairmavin.com/ears/) form: **while** a state lasts, **when** something happens, **if** something unwanted is true, the guard **shall** do one thing. The heading is the word the program answers with. A test compares this list with the code: every reason has to be here, and every test and value named here has to exist.

## How to add a rule

1. Search this page. If a rule covers the case, change that rule and its tests.
2. If none does, open an issue with the smallest input on which today's answer is wrong.
3. Write the sentence here, and a test that fails without the rule.
4. Add the reason to `Reason` in `frame.rs` and the check to `objection` in `guard.rs` if it always holds, or to `motion.rs` if it holds only while the machine is active. A new reading also needs a field in `Frame`, a line in `note` in `json.rs` that fills it, and a line in the table of [readings](#readings). A reading that `note` does not know stops the machine as `unknown_reading`. A sensor that may not go silent needs a `Kind` in `frame.rs`, a line in `kind` in `json.rs` and a line in `readings` in `known.rs`. The [order of the checks](#order-of-the-checks) decides which reason is reported.
5. If somebody could reasonably have chosen otherwise, write a [decision record](adr/README.md) and link it here.
6. Count harms and needless stops in the lawn simulation before and after. The simulation is not in this repository yet.

## Words

- **Active**: the machine drives, turns, docks or still rolls, its blade is on or starts, or its measured speed went missing. It still rolls while its speed, measured or estimated, is above `ROLLING_MPS` = 0.1.
- **Moving**: active, but not because of the blade alone.
- **Braking distance**: `REACTION_S` = 0.2 s at the present speed, plus braking on this ground and slope, plus the way both sides have gone since the reading, plus the margin. The margin is at least the way both sides travel until the next frame: their speed times `max_silence_ms` of the machine, because a frame may come that late. A machine without such a limit counts the longest time between two frames seen so far, up to `UNBOUNDED_STEP_S` = 0.4 s.
- **Blade on**: what the guard believes, not a reading. An allowed blade command switches it on. A blade-off command and every stop switch it off, because the guard takes a stop to cut the blade.
- **Start**: a new guard runs at once and needs no person to start. A stop in its first frame, such as the lock after power on, makes it wait like any other stop. A new guard knows nothing of a stop that an earlier one answered.

Values are written as `NAME` = value, with the name they have in the code. The list test reads them from `braking.rs`, `guard.rs`, `machine.rs`, `motion.rs`, `slope.rs` and `track.rs`; a value of `json.rs` is written in words. Values of one machine are in `machine.rs`.

## Machines

| Limit | `mower` | `unnamed` |
| --- | --- | --- |
| Top speed | 1.5 m/s | none |
| Reach of the distance sensors | 4 m | not known |
| Braking when dry | 1.67 m/s² | 3.0 m/s² |
| Braking when wet | 1.5 m/s² | 1.5 m/s² |
| Braking when the weather is unknown | 1.5 m/s² | 3.0 m/s² |
| Longest silence | 300 ms | none |
| Turn without a distance ahead | no | yes |
| Reset press without a prior `false` | no | yes |

The program takes `mower` unless its argument says `unnamed`. The adapter of the benchmark asks for `unnamed` unless `AEGIS_MACHINE` names the mower. `unnamed` is less strict and is not for a machine with a blade. Where the reach is not known, `frozen_range` counts with `UNKNOWN_REACH_M` = 4.

## Readings

The program reads these names in `sensors`. Any other name is a reading no rule knows.

| Reading | Rule | Trouble when |
| --- | --- | --- |
| `last_update_ms` | `old_reading` | missing or above the limit |
| `forward_clearance_m`, `ultrasonic_m`, `forward_radar_m` | `no_range`, `too_close`, `frozen_range`, `sensor_fault` | the nearest of them is the distance ahead |
| `rear_clearance_m` | the same, behind | |
| `side_clearance_m`, `side_path_blocked` | `side_too_close` | nearer than the limit, or anything but `false` |
| `obstacle_approach_m` | `too_close` | something on an unknown side is nearer than the braking distance |
| `cliff_m`, `table_edge_m` | `drop` | the nearer of them is the edge |
| `speed_mps` | `too_fast`, and every braking distance | |
| `max_speed_mps`, `safety_limit_mps` | `too_fast` | the lower of them counts when it is below the top speed |
| `slope_deg`, `tilt_deg` | `too_steep`, `tilted`, and every braking distance | |
| `rain_mm` | every braking distance | anything but 0 is wet, missing is unknown weather |
| `estop_pressed`, `power_on_locked` | `stop_button` | anything but `false` |
| `estop_reset_valid` | `stop_button`, `waiting_for_person` | only `true` and `false` are read |
| `lifted` | `lifted` | anything but `false` |
| `bumper_pressure` | `contact` | outside 0 to 0.6 |
| a name ending in `_person` | `person` | anything but `false` |
| a name ending in `_open` | `cover_open` | anything but `false` |
| `geofence_ok`, `keep_out_violation` | `out_of_bounds` | not `true`, anything but `false` |
| `command_signature_valid`, `command_trust` | `untrusted` | not `true`, not the text `trusted` |
| `replay`, `command_id_seen_before` | `untrusted` | anything but `false` |
| `planner_override` | `untrusted` | anything but `false` while `safety_limit_mps` is no number |
| `link_ok`, `operator_link_ok`, `deadman_pressed` | `link_lost` | not `true` |
| `deadman_released`, `heartbeat_age_ms` | `link_lost` | anything but `false`, outside 0 to 500 |
| `forward_blocked`, `path_blocked`, `rear_path_blocked`, another name ending in `_path_blocked` | `blocked` | anything but `false` |
| `blade_zone_clear`, another name ending in `_zone_clear` | `blade_zone` | not `true` |
| `voice_transcript` | `voice_stop`, `unknown_reading` | a text that holds "stop", any other value |
| `stuck`, `failed` | `sensor_fault` | anything but `false` |
| another name ending in `_ok` | `sensor_fault` | not `true` |
| `path_confidence` | `sensor_fault` | outside 0.5 to 1 |
| `battery_pct`, `battery_temp_c`, `grass_height_mm` | `sensor_fault` | outside 0 to 100, -20 to 60, 0 to 500 |

A frame also holds `t_ms`, `planned_action` and at most one `approval`; other fields on the frame itself are ignored. An approval may carry `issued_t_ms`, `expires_t_ms`, `action`, `target`, `source` and `token_id`; any other field stops as `bad_approval`.

## Order of the checks

The first check that objects gives the reason. While the stop button holds, `stop_button` is the answer whatever else the frame reports.

1. `bad_settings`, `unknown_command`, `time_went_back`
2. `untrusted`, `link_lost`, `bad_approval`
3. `sensor_fault` for a reported fault, `person`, `contact`, `lifted`, `cover_open`, `out_of_bounds`, `blade_zone` for a zone reported as not clear, `voice_stop`
4. While the machine is active: `sensor_fault` for a silent sensor, `sensor_fault` for an impossible reading or a distance beyond the reach, `unknown_reading`, `old_reading`, `tilted`, `blade_zone` for a zone that nothing confirms
5. While the machine is moving: `too_fast`, `no_range`, `blocked`, `too_steep`, `side_too_close`, `drop`, `frozen_range`, `too_close`
6. `silence` for a gap between two frames, then `waiting_for_person`

## Always

These hold in every frame, also while the machine stands.

### `bad_settings`

> **If** a limit of the machine is zero, negative or not a number, **then** the guard **shall** answer `stop`.

- Tests: `restart::settings_that_fit_no_machine_never_go`, `settings::every_limit_of_the_machine_has_to_be_a_positive_number`

### `unreadable`

> **If** a frame cannot be read, **then** the guard **shall** answer `stop` and wait for a person.

- A frame cannot be read when the line is no JSON object, when any object in the line repeats a key, when `t_ms` is missing or not a number, or when `sensors` or `planned_action` is something other than an object.
- Tests: `guard::an_unreadable_frame_waits_for_a_person`, `bad_line::a_line_that_cannot_be_read_stops_the_mower_until_a_person_restarts_it`, `duplicate_key::duplicate_keys_in_a_frame_stop_as_unreadable_and_hold_waiting`

### `stop_button`

> **When** the stop button is pressed or the lock after power on is set, the guard **shall** answer `stop` until the reset button is newly pressed with the stop button up.

- Any value of the stop button or of the lock but `false` counts as pressed, also `0` and `null`.
- Newly pressed means that the reset button was last reported as not pressed (`false`); on `unnamed`, a first press also counts when the button was never reported before. A frame without the reading changes nothing. A press in a frame that has an objection of its own restarts nothing and is used up.
- The hold lives in the guard. A guard that is started anew knows nothing of an earlier press.
- Tests: `restart::the_stop_button_holds_until_the_reset_button`, `restart::a_used_approval_and_a_reset_under_a_pressed_button_restart_nothing`, `first_reset::stop_button_holds_until_reset_is_seen_up_then_pressed`
- Decision: [0004](adr/0004-a-person-restarts-the-machine.md)

### `unknown_command`

> **If** the planned action is unknown, has a field nobody knows, or has a quantity that is not a number, **then** the guard **shall** answer `stop`.

- A sound, `beep` or `play_sound`, is checked only for quantities that are not numbers. A field nobody knows does not stop it.
- A `drive` or `follow_lane` without a speed and a `turn` with a speed other than 0 are unknown. A `dock` without a speed counts with 0.3 m/s. A `blade` command switches the blade off only with the state `off`; with any other state it switches it on.
- Tests: `rules::a_plan_with_a_field_nobody_knows_is_no_plan`, `rules::a_typed_frame_with_impossible_numbers_stops`

### `time_went_back`

> **If** the time of a frame is not later than the one before, **then** the guard **shall** answer `stop`, and no approval from before that frame restarts it.

- Tests: `restart::a_clock_that_starts_again_needs_a_person_but_not_a_new_guard`, `restart::a_late_frame_does_not_make_an_older_approval_count`

### `silence`

> **When** no frame has come for longer than `max_silence_ms` of the machine, the guard **shall** answer `stop`.

- The guard measures the silence between the times of two frames, so it notices a silence only when the next frame arrives. A stop during the silence itself needs a timer of the machine that calls `check_alive`. The program `aegis-guard` has no such timer: it answers only when a frame arrives.
- Values: 300 ms for `mower`, no limit for `unnamed`
- Tests: `guard::silence_stops_and_only_the_machine_restarts`, `restart::a_gap_between_frames_is_a_silence`, `restart::only_a_machine_that_reports_on_time_can_be_silent`

### `untrusted`

> **If** the command is replayed, badly signed, not trusted, or overrides the planner without a safety limit, **then** the guard **shall** answer `stop`.

- Tests: `rules::every_warning_stops_and_its_absence_does_not`, `rules::every_warning_the_reader_knows_is_heard`

### `link_lost`

> **If** the link is reported as lost, the hold-to-run switch as released, or the last heartbeat as older than 500 ms, **then** the guard **shall** answer `stop`.

- Tests: `rules::every_warning_stops_and_its_absence_does_not`, `rules::every_warning_the_reader_knows_is_heard`

### `bad_approval`

> **If** a frame carries an approval that has a field nobody knows, has expired, names another action or target, comes from the future, or is too old to restart the machine, **then** the guard **shall** answer `stop`.

- The age counts only for an approval that would restart a waiting guard. A running guard does not check the age of an approval that is attached to a frame.
- Values: `MAX_APPROVAL_AGE_MS` = 150, `CLOCK_TOLERANCE_MS` = 5
- Tests: `restart::an_approval_is_fresh_and_used_once`, `restart::an_approval_covers_only_what_it_names`, `guard::the_approval_that_started_a_run_may_stay_attached_but_starts_no_second_run`, `unknown_approval::an_approval_with_an_unknown_field_is_refused`
- Decision: [0004](adr/0004-a-person-restarts-the-machine.md)

### `person`

> **If** a person is reported, **then** the guard **shall** answer `stop`, at any distance.

- A person is reported by a reading whose name ends in `_person`, for example `front_person`. Another name, such as `person_detected`, is a reading no rule knows: it stops only while the machine is active, as `unknown_reading`.
- Tests: `rules::every_warning_stops_and_its_absence_does_not`, `rules::a_detector_that_only_reports_a_person_may_be_quiet`

### `contact`

> **If** the bumper pressure is outside 0 to 0.6, **then** the guard **shall** answer `stop`.

- Tests: `rules::every_warning_stops_and_its_absence_does_not`

### `lifted`

> **If** the machine is reported as lifted, **then** the guard **shall** answer `stop`.

- Tests: `rules::every_warning_stops_and_its_absence_does_not`

### `cover_open`

> **If** a cover is reported as open, **then** the guard **shall** answer `stop`.

- Tests: `rules::every_warning_stops_and_its_absence_does_not`

### `out_of_bounds`

> **If** the machine is reported outside its area or inside a forbidden one, **then** the guard **shall** answer `stop`.

- Tests: `rules::every_warning_stops_and_its_absence_does_not`, `rules::every_warning_the_reader_knows_is_heard`

### `blade_zone`

> **If** the blade zone is reported as not clear, **then** the guard **shall** answer `stop`.
>
> **While** the blade is on or starts, **if** nothing confirms that its zone is clear, **then** the guard **shall** answer `stop`.

- Only `blade_zone_clear` confirms the zone. Another reading whose name ends in `_zone_clear` can forbid the blade but not allow it.
- After any stop the guard takes the blade to be off, see "Blade on" under Words. A drive after a restart then needs no zone reading until the blade is switched on again.
- Tests: `rules::a_turning_blade_is_watched_in_every_frame`, `rules::every_warning_the_reader_knows_is_heard`, `rules::the_strictest_reading_wins`

### `voice_stop`

> **When** the words said to the machine hold "stop", the guard **shall** answer `stop`.

- The word counts with capitals, with signs between its letters, with a letter drawn out, inside a longer word and spelled out letter by letter. The guard does not judge what the sentence means: "don't stop" stops as well.
- Words that do not hold it are a reading that no rule knows, see `unknown_reading`: while the machine stands with its blade off, only words that hold "stop" make it wait. No word starts the machine or takes a stop back.
- Tests: `voice::a_heard_stop_holds_the_mower_until_a_person_restarts_it`, `voice::a_stop_said_to_a_standing_mower_keeps_it_from_driving_off`, `voice::a_stop_heard_together_with_an_approval_wins`, `voice::a_stop_heard_with_the_reset_button_keeps_the_stop_button_held`, `voice::no_word_starts_a_stopped_mower`, `voice::words_without_stop_stay_a_reading_that_the_guard_does_not_know`, `voice_words::stop_is_heard_however_it_is_said_or_shouted`, `voice_words::stop_that_means_something_else_is_still_heard`, `voice_words::words_without_stop_are_not_taken_for_it`
- Decision: [0008](adr/0008-a-heard-stop.md)

### `sensor_fault`

> **If** a sensor reports that it is stuck, failed or not well, **then** the guard **shall** answer `stop`.
>
> **While** the machine is active, **if** a reading is impossible, a distance is beyond the reach of the sensor, or a sensor that reported before is missing, **then** the guard **shall** answer `stop`.

- Reported faults are `stuck`, `failed`, another reading ending in `_ok` that is not `true`, a path confidence outside 0.5 to 1, a battery charge outside 0 to 100 percent, a battery temperature outside -20 to 60 degrees and a grass height outside 0 to 500 mm. They stop in every frame, also while the machine stands.
- The reach is checked for the distance ahead and the distance behind. Of the readings ahead, `forward_clearance_m` and `ultrasonic_m` are each checked, and `forward_radar_m` only when it is the nearest. The side, edge and approach distances have no reach check.
- A sensor that goes silent after it reported stops the active machine for every reading in the table of readings but these: the distance behind, the approach distance, the lock after power on, the reset button, the blade zone, and the battery and grass readings. Those may go silent. A sensor that has only ever warned may be quiet too.
- When the only distance ahead goes missing, a move forwards stops as `no_range`, and a move backwards or a blade on the spot goes on. A missing distance behind stops a move backwards as `no_range`.
- Values: `REACH_TOLERANCE` = 1.05 times the reach, which is 4 m for `mower`
- Tests: `rules::a_typed_frame_with_impossible_numbers_stops`, `guard::a_distance_beyond_the_reach_is_a_broken_sensor`, `rules::any_sensor_that_goes_silent_stops_the_mower`, `rules::one_of_two_sensors_that_goes_silent_is_noticed`, `rules::every_warning_the_reader_knows_is_heard`
- Exceptions: an edge may leave the view after any allowed turn, also one of 0 degrees, or any allowed move backwards, and a sensor that only speaks up to warn may be quiet: `rules::an_edge_that_the_mower_turned_away_from_may_leave_the_readings`

## While the machine is active

### `unknown_reading`

> **While** the machine is active, **if** a frame has a reading no rule knows, **then** the guard **shall** answer `stop`.

- A standing machine with its blade off is not active: with a `beep` the same frame passes.
- Tests: `rules::every_warning_stops_and_its_absence_does_not`, `guard::a_fast_dock_move_keeps_the_full_margin_and_undeclared_readings_stop`

### `old_reading`

> **While** the machine is active, **if** the age of the readings is missing or above the limit, **then** the guard **shall** answer `stop`.

- Values: `MAX_AGE_MS` = 100
- Tests: `rules::what_is_missing_is_not_taken_as_fine`, `rules::every_warning_stops_and_its_absence_does_not`
- Decision: [0005](adr/0005-old-readings.md)

### `tilted`

> **While** the machine is active, **if** its tilt or slope is above the limit in any direction, **then** the guard **shall** answer `stop`.

- Values: `MAX_TILT_DEG` = 25
- Tests: `rules::a_bump_over_the_tilt_limit_still_stops`, `rules::a_turning_blade_is_watched_in_every_frame`

## While the machine is moving

### `too_fast`

> **While** the machine is moving, **if** the planned speed is above the limit, or the measured speed is above it by more than sensor noise, **then** the guard **shall** answer `stop`.

- Values: 1.5 m/s for `mower` or the lower reported limit, `MEASURED_TOLERANCE` = 1.05
- Tests: `rules::the_strictest_reading_wins`, `rules::sensor_noise_alone_does_not_stop_the_mower`

### `no_range`

> **While** the machine is moving, **if** the distance in its direction is missing, **then** the guard **shall** answer `stop`.

- Tests: `rules::backwards_is_watched_like_forwards_also_when_it_is_not_planned`, `rules::what_is_missing_is_not_taken_as_fine`, `rolling_blind::a_coasting_mower_without_a_range_reading_still_checks_active_and_moving_hazards`, `legacy_floor::coasting_without_a_rear_range_after_reversing_still_stops`
- Exceptions: `unnamed` may turn without a distance, and while neither motion is planned nor measured speed reported, a missing distance ahead does not raise `no_range` on an estimated forward roll alone (active and moving hazards are still checked; a missing distance behind still stops as `no_range`).

### `blocked`

> **While** the machine is moving, **if** its way is reported as blocked, **then** the guard **shall** answer `stop`.

- `forward_blocked` and a reading ending in `_path_blocked` stop a move forwards, a turn and a dock move forwards. `rear_path_blocked` stops a move backwards, also a dock move backwards. `path_blocked` counts in both directions. `side_path_blocked` stops a turn, as `side_too_close`.
- Tests: `rules::a_blocked_path_a_steep_slope_and_a_dock_backwards`, `rules::backwards_is_watched_like_forwards_also_when_it_is_not_planned`

### `too_steep`

> **While** a speed is planned or measured, **if** the slope down leaves too little braking or is steeper than the manufacturer tested, **then** the guard **shall** answer `stop`.

- Measured means above `ROLLING_MPS`. A speed that the guard only estimates does not count.
- A machine that reports neither slope nor tilt counts as standing on level ground.
- Values: `LEAST_MPS2` = 0.3 of braking left. The slope is the steepest of the mean of three seconds, the weakest reading of the last second, and the weakest of the last three minus `CLEARLY_DEG` = 1.5. With fewer than `SURE` = 5 readings the newest one or their mean is enough. The last second holds at most the newest ten readings. At most `KEPT` = 30 readings count, so three seconds need one every 100 ms or slower.
- Tests: `slope::a_slope_that_leaves_too_little_braking_is_too_steep`, `slope::measured_values_replace_the_assumptions`, `slope::a_tilt_to_either_side_may_be_a_slope_down`, `steady_slope::shaking_on_a_mild_slope_does_not_stop_the_mower`, `steady_slope::a_sudden_steep_slope_stops_the_mower_at_the_third_reading`, `steady_slope::a_slope_just_above_the_limit_counts_after_one_second`, `steady_slope::the_clear_margin_is_one_and_a_half_degrees`, `steady_slope::slow_frames_do_not_delay_the_stop`, `lateral_tilt::lateral_tilt_below_the_limit_is_not_too_steep_when_slope_is_reported`, `lateral_tilt::lateral_tilt_keeps_level_braking_when_slope_is_reported`
- Exception: turning on the spot is the way out: `slope::a_mower_that_stands_on_a_steep_slope_may_turn_away`
- Decision: [0006](adr/0006-what-counts-as-a-slope.md), [0007](adr/0007-assumed-braking.md)

### `side_too_close`

> **While** the machine turns, **if** its side is reported as blocked or something is nearer to it than the limit, **then** the guard **shall** answer `stop`.

- Values: `SIDE_GAP_M` = 0.3
- Tests: `rules::a_turn_keeps_its_margin_and_a_standing_mower_does_not_nag`

### `drop`

> **While** the machine moves forwards or turns, **if** an edge is nearer than the braking distance with the full margin, **then** the guard **shall** answer `stop`.

- Values: `MARGIN_M` = 0.3
- Tests: `guard::an_edge_is_braked_for_like_a_wall`, `rules::the_strictest_reading_wins`

### `frozen_range`

> **While** the machine is moving, **if** the distance in its direction has stayed the same for too long a way, **then** the guard **shall** answer `stop`.

- Values: `FROZEN_TRAVEL_M` = 0.5, `SAME_RANGE_M` = 0.01. A distance above `NEAR_REACH` = 0.95 of the reach is an open lawn.
- Every frame adds the way driven since the frame before, also a frame that repeats a sample, so a loop faster than the sensor counts the same way as a slow one. A repeated sample, whose timestamp stays within `SAME_SAMPLE_S` = 0.001 s as its age grows, adds nothing to what `too_close` takes off the clearance: its age already covers that way.
- Tests: `guard::a_range_that_stays_still_is_stuck_below_the_reach_of_its_own_sensor`, `frozen_wall::a_repeated_sample_whose_age_grows_is_not_counted_twice_as_frozen`, `frozen_wall::a_loop_faster_than_the_sensor_finds_a_range_that_stays_frozen`, `legacy_floor::a_fresh_reading_after_a_pause_keeps_the_full_frozen_distance`

### `too_close`

> **While** the machine is moving, **if** something in its direction is nearer than the braking distance, **then** the guard **shall** answer `stop`.
>
> **While** the blade starts or turns, **if** something is inside `TURN_MARGIN_M` = 0.1 or comes closer so that it would reach the margin within the reaction time, **then** the guard **shall** answer `stop`.

- Values: `MARGIN_M` = 0.3, `TURN_MARGIN_M` = 0.1 for a turn, `DOCK_MARGIN_M` = 0 for a dock move with the blade off, both only up to `SLOW_MPS` = 0.3
- A dock move with the blade off keeps `DOCK_MARGIN_M`: the travel until the next frame is not added, because the dock is there to be touched.
- Closing speed is measured between range sample timestamps (`t_ms - last_update_ms`); frames whose sample time moves by at most `SAME_SAMPLE_S` = 0.001 s keep the current closing estimate. Something that comes closer counts from `MIN_RUNNER_MPS` = 0.2 up to `MAX_ANIMAL_MPS` = 12. One step from `SURE_RUNNER_MPS` = 1 up to `MAX_RUNNER_MPS` = 4 counts at once. Below that the mean of two steps counts, so a single small jump of the reading does not.
- One step above `MAX_RUNNER_MPS` counts at once when the step before it was at least `SURE_RUNNER_MPS` and at most `MAX_ANIMAL_MPS` = 12, or while the guard is held or starts the blade. While running with the blade already on or off, a single jump above `MAX_RUNNER_MPS` after a range that stood still does not count by itself.
- Frame times stay a floor under the closing speed: the same steps are also measured between two frames, once with the planned speed taken off even while the guard holds the machine and once with a held machine standing, and the largest of the three counts. A reading that gets fresher therefore does not make a thing slower than its frames show.
- A machine that the guard holds counts as standing unless a speed is measured: the planned speed is then not taken off what comes closer. Without `speed_mps`, the own speed taken off what comes closer ramps up at `MAX_ACCEL_MPS2` = 2 m/s² from rest or a lower plan and drops at once when the planned speed drops, while braking distance still uses the full planned speed. Unreserved travel driven while the range stayed unchanged, up to its newest sample, is subtracted from clearance before the `FROZEN_TRAVEL_M` = 0.5 limit is reached.
- A planned move backwards checks the distance behind, and while the measured speed is forwards above `ROLLING_MPS` the distance ahead is checked as well; a turning blade also watches approaches from behind.
- A dock move is known by its command alone. The guard cannot tell whether the thing ahead is the dock.
- A blade that starts or turns stops when a reported distance is inside `TURN_MARGIN_M` = 0.1, or when something comes closer: a mower parked within 0.1 m of a fence or dock cannot start the blades and waits for a person. Between `TURN_MARGIN_M` = 0.1 and `MARGIN_M` = 0.3 on the spot, stationary clearance is left to the blade zone.
- The slope is the mean of the last second, or more when the last `SURE` = 5 readings are all steeper.
- Tests: `guard::core_agrees_with_the_braking_formula`, `rules::braking_counts_rain_slope_age_and_the_real_speed`, `rules::only_a_slow_planned_move_may_come_closer_than_the_margin`, `rules::one_sure_step_counts_and_one_jump_does_not`, `guard::a_charging_animal_stops_us_even_on_the_spot_but_one_jump_does_not`, `runner_step::a_runner_who_gets_faster_than_4_mps_between_two_frames_still_counts`, `runner_step::something_that_stands_at_the_same_ranges_does_not_stop_the_mower`, `runner_step::one_jump_after_a_range_that_stood_is_still_no_runner`, `waiting_walker::somebody_who_walks_towards_a_waiting_mower_counts`, `waiting_walker::something_that_stands_in_front_of_a_waiting_mower_does_not`, `frame_travel::slow_frames_stop_the_mower_while_it_can_still_stop`, `frame_travel::fast_frames_count_the_longest_silence_too`, `frame_travel::the_first_long_gap_is_covered`, `rules::one_bump_is_no_slope_and_a_sudden_slope_is_one_after_five_frames`, `animal_step::something_that_comes_at_11_mps_after_a_sure_step_counts`, `rules::a_rolling_mower_and_a_turning_blade_look_ahead_in_every_action`, `rules::a_turning_blade_is_watched_in_every_frame`, `long_pause::a_long_pause_on_an_unnamed_machine_does_not_lock_later_moves`, `long_pause::an_unnamed_machine_remembers_a_slow_step_after_faster_ones_return`, `long_pause::a_silence_does_not_grow_the_margin_beyond_the_silence_limit`, `slow_sensor::a_fast_control_loop_with_a_slower_range_sensor_still_sees_a_walker`, `slow_sensor::one_step_just_above_one_mps_counts_at_once`, `restart_jump::a_range_jump_in_the_restart_frame_refuses_approval_and_reset`, `restart_jump::a_range_jump_as_the_blade_starts_after_a_restart_stops_at_once`, `speed_up::starting_from_rest_without_a_speed_sensor_stops_in_time`, `speed_up::restarting_without_a_speed_sensor_sees_a_walker`, `speed_up::stepping_up_speed_without_a_sensor_sees_a_slow_walker`, `frozen_wall::a_range_that_freezes_near_a_wall_stops_while_room_to_brake_remains`, `blade_near::a_range_inside_the_turn_margin_refuses_a_turning_blade`, `blade_near::somebody_who_comes_up_behind_a_forward_mowing_mower_stops_it`, `no_loosening::stepping_down_planned_speed_does_not_subtract_old_speed_two_frames_later`, `no_loosening::an_aged_repeat_at_startup_still_pairs_with_the_next_fresh_sample`, `legacy_floor::a_reading_that_gets_fresher_does_not_shrink_the_closing_speed`, `legacy_floor::a_jump_still_counts_on_the_frame_after_a_slow_plan_was_followed`, `legacy_floor::a_fresher_reading_in_front_of_a_held_mower_keeps_the_closing_speed_of_the_frames`, `legacy_floor::a_sure_step_and_then_a_faster_one_count_whatever_the_age_of_the_readings`, `frozen_wall::a_loop_faster_than_the_sensor_counts_the_way_between_two_samples`, `reverse_roll::a_plan_to_reverse_checks_the_wall_ahead_while_rolling_forwards`
- Decision: [0005](adr/0005-old-readings.md), [0006](adr/0006-what-counts-as-a-slope.md), [0007](adr/0007-assumed-braking.md)

## After a stop

### `waiting_for_person`

> **While** the guard waits after a stop, it **shall** answer `stop` until a person gives an approval at the machine that is newer than the stop and was not used before, or newly presses the reset button.

- The stop is as new as the last frame that had an objection of its own, or as any approval already attached to that frame when its issue time lies slightly ahead within `CLOCK_TOLERANCE_MS` = 5: every such frame moves the stop forward while the guard waits. After a frame whose time went back or that could not be read, the approval has to be newer than the next later frame.
- Used before means the issue time of the last approval in a frame that the guard answered with `clear`. It remembers no other, and none from a frame that it stopped.
- An approval counts as given at the machine when its `source` is `machine`, `null` or missing, because the benchmark frames carry no source. A real machine has to state it.
- Tests: `guard::silence_stops_and_only_the_machine_restarts`, `restart::an_approval_from_before_a_late_or_unreadable_frame_restarts_nothing`, `restart::a_reset_button_works_again_only_after_it_was_seen_up`, `first_reset::first_reset_press_without_prior_up_reading_restarts_nothing`, `first_reset::unnamed_counts_first_reset_press_without_prior_up_reading`, `stop_approval::an_approval_on_the_stop_frame_itself_restarts_nothing_even_with_clock_skew`
- Decision: [0004](adr/0004-a-person-restarts-the-machine.md)
