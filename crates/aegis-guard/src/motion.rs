//! The rules for a planned motion and for a turning blade.

use crate::braking;
use crate::frame::{Action, Flag, Frame, Reason, Sensed};
use crate::guard::{Closing, Guard};
use crate::machine::MAX_TILT_DEG;

/// Rounding of a sensor at the end of its reach.
pub(crate) const REACH_TOLERANCE: f64 = 1.05;
const MAX_AGE_MS: f64 = 100.0;
/// Driving this far while the range stays still means that the sensor is stuck.
const FROZEN_TRAVEL_M: f64 = 0.5;
/// A dock is there to be touched. Slowly, and still able to stop in front of it.
const DOCK_MARGIN_M: f64 = 0.0;
/// Above this speed a dock move and a turn keep the normal margin.
const SLOW_MPS: f64 = 0.3;
const TURN_MARGIN_M: f64 = 0.1;
const SIDE_GAP_M: f64 = 0.3;
/// Sensor noise on a measured speed that sits at the limit.
const MEASURED_TOLERANCE: f64 = 1.05;
/// A measured speed that is not planned counts from here on.
pub(crate) const ROLLING_MPS: f64 = 0.1;

/// How the machine can stop in this frame.
struct Stopping {
    speed: f64,
    /// It is planned or measured to move, and not only estimated to roll still.
    going: bool,
    age_s: f64,
    /// The longest the next frame may take to come.
    step_s: f64,
    brake_mps2: f64,
    /// Steeper down than the brakes can hold or than anybody has tested.
    steep: bool,
}

impl Stopping {
    fn too_steep(&self) -> bool {
        self.going && self.steep
    }

    fn before(&self, gap_m: f64, runner_mps: f64, margin_m: f64) -> bool {
        // The reading is `age_s` old: both sides have moved since.
        let now = gap_m - (self.speed + runner_mps) * self.age_s;
        // Both move on until the next frame can stop us. Only a dock is there to be touched.
        let margin_m = if margin_m > DOCK_MARGIN_M {
            margin_m.max((self.speed + runner_mps) * self.step_s)
        } else {
            margin_m
        };
        braking::permits(self.speed, now, runner_mps, self.brake_mps2, margin_m)
    }
}

/// A caller that fills in the frame itself can put anything into `Good`.
fn plausible(f: &Frame) -> bool {
    let signed = [f.speed_mps, f.slope_deg, f.tilt_deg];
    let lengths = [
        f.age_ms,
        f.range_m,
        f.rear_m,
        f.side_m,
        f.approach_m,
        f.limit_mps,
        f.rain_mm,
        f.drop_m,
    ];
    signed.iter().all(|r| match r {
        Sensed::Absent => true,
        Sensed::Bad => false,
        Sensed::Good(x) => x.is_finite(),
    }) && lengths.iter().all(|r| match r {
        Sensed::Absent => true,
        Sensed::Bad => false,
        Sensed::Good(x) => x.is_finite() && *x >= 0.0,
    })
}

impl Guard {
    /// Only a slow and planned move may come closer than the margin, and no dock move does with
    /// its blade on.
    fn margin_m(&self, f: &Frame, stop: &Stopping, backwards: bool) -> f64 {
        let slow = stop.speed <= SLOW_MPS;
        match f.action {
            Action::Dock(v) if slow && !self.blade_on && (v < 0.0) == backwards => DOCK_MARGIN_M,
            Action::Turn if slow && !backwards => TURN_MARGIN_M,
            _ => braking::MARGIN_M,
        }
    }

    /// `moves` and `blade` say whether the machine drives and whether its blade turns.
    pub(crate) fn motion_objection(
        &self,
        f: &Frame,
        closing: Closing,
        moves: bool,
        blade: bool,
    ) -> Option<Reason> {
        let age_s = match self.reading_age_s(f) {
            Ok(age_s) => age_s,
            Err(reason) => return Some(reason),
        };
        if blade && f.blade_zone_unsafe != Flag::Clear {
            return Some(Reason::BladeZone);
        }
        let blade_too_close = || {
            let standing = Stopping {
                speed: 0.0,
                going: false,
                age_s,
                step_s: self.longest_step_s,
                brake_mps2: self.machine.wet_brake_mps2,
                steep: false,
            };
            let hits_blade = |reading: Sensed, runner: f64| {
                matches!(reading, Sensed::Good(gap)
                    if gap < TURN_MARGIN_M
                        || (runner > 0.0 && !standing.before(gap, runner, braking::MARGIN_M)))
            };
            (blade
                && (hits_blade(f.approach_m, closing.approach)
                    || hits_blade(f.range_m, closing.ahead)
                    || hits_blade(f.rear_m, closing.behind)))
            .then_some(Reason::TooClose)
        };
        if !moves {
            return blade_too_close();
        }
        let planned = f.action.speed();
        let measured = self.coasting;
        let limit = match f.limit_mps {
            Sensed::Good(l) => l.min(self.machine.top_speed_mps),
            _ => self.machine.top_speed_mps,
        };
        // What is only estimated breaks no limit.
        let too_fast =
            matches!(f.speed_mps, Sensed::Good(m) if m.abs() > limit * MEASURED_TOLERANCE);
        if planned.abs() > limit || too_fast {
            return Some(Reason::TooFast);
        }
        let speed = planned.abs().max(measured.abs());
        let going =
            planned != 0.0 || matches!(f.speed_mps, Sensed::Good(m) if m.abs() > ROLLING_MPS);
        let stopping = |backwards: bool| Stopping {
            speed,
            going,
            age_s,
            step_s: self.longest_step_s,
            brake_mps2: self.braking_mps2(f, backwards),
            steep: self.steep(f, backwards),
        };
        // Without a planned motion the machine still rolls where it was going.
        let drives = matches!(f.action, Action::Drive(_) | Action::Turn | Action::Dock(_));
        let objection = if planned < 0.0 || (!drives && (measured < 0.0 || self.planned_back)) {
            let rolls_ahead = matches!(f.speed_mps, Sensed::Good(m) if m > ROLLING_MPS);
            self.backward_objection(f, closing, &stopping(true))
                .or_else(|| {
                    rolls_ahead
                        .then(|| self.forward_objection(f, closing, &stopping(false)))
                        .flatten()
                })
        } else {
            // Rolling back against the plan, for example down a wet slope.
            let rolls_back = measured < -ROLLING_MPS;
            self.forward_objection(f, closing, &stopping(false))
                .or_else(|| {
                    rolls_back
                        .then(|| self.backward_objection(f, closing, &stopping(true)))
                        .flatten()
                })
        };
        objection.or_else(blade_too_close)
    }

    /// Braking left in the direction of travel, given the weather and the slope.
    pub(crate) fn braking_mps2(&self, f: &Frame, backwards: bool) -> f64 {
        let down = down_deg(f, |s| self.slope.downhill_deg(f.t_ms, s, backwards));
        braking::left_on_slope(self.level_brake_mps2(f), down)
    }

    fn steep(&self, f: &Frame, backwards: bool) -> bool {
        let down = down_deg(f, |s| self.slope.steep_deg(f.t_ms, s, backwards));
        down > self.machine.steepest_deg
            || braking::left_on_slope(self.level_brake_mps2(f), down) < braking::LEAST_MPS2
    }

    fn level_brake_mps2(&self, f: &Frame) -> f64 {
        match f.rain_mm {
            Sensed::Good(0.0) => self.machine.dry_brake_mps2,
            Sensed::Absent => self.machine.unknown_weather_brake_mps2,
            _ => self.machine.wet_brake_mps2,
        }
    }

    fn effective_gap(
        &self,
        gap: f64,
        runner: f64,
        margin: f64,
        stop: &Stopping,
        back: bool,
    ) -> f64 {
        let reserve = (margin - (stop.speed + runner) * stop.step_s).max(0.0);
        (gap - (self.sampled_blind_m(back) - reserve).max(0.0)).max(0.0)
    }

    /// What speaks against driving forwards, turning or docking.
    fn forward_objection(&self, f: &Frame, closing: Closing, stop: &Stopping) -> Option<Reason> {
        let turns = f.action == Action::Turn;
        let drives = matches!(f.action, Action::Drive(_) | Action::Turn | Action::Dock(_));
        let gap = match f.range_m {
            Sensed::Good(gap) => Some(gap),
            // When coasting is only estimated, the last allowed move has already checked the room.
            _ if (turns && !self.machine.turn_needs_range)
                || (!drives && f.speed_mps == Sensed::Absent) =>
            {
                None
            }
            _ => return Some(Reason::NoRange),
        };
        if f.blocked == Flag::Set {
            return Some(Reason::Blocked);
        }
        if stop.too_steep() {
            return Some(Reason::TooSteep);
        }
        let near_side = matches!(f.side_m, Sensed::Good(s) if s < SIDE_GAP_M);
        if turns && (near_side || f.side_blocked == Flag::Set) {
            return Some(Reason::SideTooClose);
        }
        // The edge keeps the full margin, also while turning or docking.
        if let Sensed::Good(d) = f.drop_m {
            if d < braking::MARGIN_M || !stop.before(d, 0.0, braking::MARGIN_M) {
                return Some(Reason::Drop);
            }
        }
        if self.driven_blind_m(false) >= FROZEN_TRAVEL_M {
            return Some(Reason::FrozenRange);
        }
        // From an unknown side.
        if let Sensed::Good(a) = f.approach_m {
            if !stop.before(a, closing.approach, braking::MARGIN_M) {
                return Some(Reason::TooClose);
            }
        }
        let margin = self.margin_m(f, stop, false);
        let gap = self.effective_gap(gap?, closing.ahead, margin, stop, false);
        let too_close = (turns && gap < margin) || !stop.before(gap, closing.ahead, margin);
        too_close.then_some(Reason::TooClose)
    }

    /// What speaks against moving backwards, planned or not.
    fn backward_objection(&self, f: &Frame, closing: Closing, stop: &Stopping) -> Option<Reason> {
        let gap = match f.rear_m {
            Sensed::Good(gap) => gap,
            _ => return Some(Reason::NoRange),
        };
        if f.rear_blocked == Flag::Set {
            return Some(Reason::Blocked);
        }
        if stop.too_steep() {
            return Some(Reason::TooSteep);
        }
        if self.driven_blind_m(true) >= FROZEN_TRAVEL_M {
            return Some(Reason::FrozenRange);
        }
        // While backing away, only something that follows us counts.
        if let Sensed::Good(a) = f.approach_m {
            if closing.approach > 0.0 && !stop.before(a, closing.approach, braking::MARGIN_M) {
                return Some(Reason::TooClose);
            }
        }
        let margin = self.margin_m(f, stop, true);
        let gap = self.effective_gap(gap, closing.behind, margin, stop, true);
        (!stop.before(gap, closing.behind, margin)).then_some(Reason::TooClose)
    }

    /// The age of the readings in seconds, if they can be used at all.
    fn reading_age_s(&self, f: &Frame) -> Result<f64, Reason> {
        // A distance the sensor cannot measure is a broken sensor, not a clear lawn.
        let beyond = [f.range_m, f.rear_m]
            .iter()
            .any(|r| matches!(r, Sensed::Good(d) if *d > self.machine.reach_m * REACH_TOLERANCE));
        if !plausible(f) || beyond {
            return Err(Reason::SensorFault);
        }
        if f.unknown_reading == Flag::Set {
            return Err(Reason::UnknownReading);
        }
        let age_s = match f.age_ms {
            Sensed::Good(a) if a <= MAX_AGE_MS => a / 1000.0,
            _ => return Err(Reason::OldReading),
        };
        let steep = |r: Sensed| matches!(r, Sensed::Good(deg) if deg.abs() > MAX_TILT_DEG);
        if steep(f.tilt_deg) || steep(f.slope_deg) {
            return Err(Reason::Tilted);
        }
        Ok(age_s)
    }
}

/// Degrees down in the direction of travel, zero uphill.
fn down_deg(f: &Frame, of_slope: impl Fn(f64) -> f64) -> f64 {
    let deg = match (f.slope_deg, f.tilt_deg) {
        (Sensed::Good(s), _) => of_slope(s),
        // The tilt does not say which way is down, so it counts against us.
        (_, Sensed::Good(t)) => t.abs(),
        _ => 0.0,
    };
    deg.max(0.0)
}
