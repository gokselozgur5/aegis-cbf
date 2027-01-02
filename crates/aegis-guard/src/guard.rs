//! The state of the guard: running, waiting for a person, or held by the stop button.

use crate::frame::{Action, Approval, Flag, Frame, Kind, Reason, Sensed};
use crate::known::Known;
use crate::machine::Machine;
use crate::motion::ROLLING_MPS;
use crate::slope::Slope;
use crate::track::{Track, SAME_SAMPLE_S};

/// An approval older than this is a leftover.
const MAX_APPROVAL_AGE_MS: f64 = 150.0;
/// Two clocks may differ by this much.
const CLOCK_TOLERANCE_MS: f64 = 5.0;
/// Readings this close together count as the same range.
const SAME_RANGE_M: f64 = 0.01;
/// A range this close to the reach is an open lawn.
const NEAR_REACH: f64 = 0.95;
/// Stands in for the reach of the range sensor when the machine does not know it.
const UNKNOWN_REACH_M: f64 = 4.0;
/// Longest frame step counted in the margin when the machine sets no silence limit.
const UNBOUNDED_STEP_S: f64 = 0.4;
/// Fastest acceleration assumed for a mower that reports no speed reading.
const MAX_ACCEL_MPS2: f64 = 2.0;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Running,
    Waiting { since_ms: f64 },
    StopButton,
}

/// A stop whose own time cannot be trusted. The next readable frame dates it.
const UNDATED: State = State::Waiting {
    since_ms: f64::INFINITY,
};

/// Speeds at which things come closer by their own motion.
#[derive(Clone, Copy)]
pub(crate) struct Closing {
    pub(crate) ahead: f64,
    pub(crate) behind: f64,
    pub(crate) approach: f64,
}

/// A distance that stays the same while the machine drives towards it.
#[derive(Clone, Copy)]
struct Still {
    range: Option<(Option<f64>, f64)>,
    travelled_m: f64,
    /// The part of it that lies before the newest sample. The age of that sample covers the rest.
    sampled_m: f64,
}

impl Still {
    const NEW: Self = Self {
        range: None,
        travelled_m: 0.0,
        sampled_m: 0.0,
    };

    fn follow(
        &mut self,
        reading: Sensed,
        sample_s: Option<f64>,
        speed: f64,
        dt: f64,
        reach_m: f64,
    ) {
        let Sensed::Good(now) = reading else {
            *self = Self::NEW;
            return;
        };
        let same = self.range.filter(|(_, r)| (r - now).abs() <= SAME_RANGE_M);
        let Some((prev_s, r)) = same.filter(|_| now < reach_m * NEAR_REACH) else {
            *self = Self {
                range: Some((sample_s, now)),
                ..Self::NEW
            };
            return;
        };
        self.travelled_m += speed * dt;
        let repeated = prev_s.zip(sample_s);
        if !repeated.is_some_and(|(a, b)| (b - a).abs() <= SAME_SAMPLE_S) {
            self.range = Some((sample_s, r));
            self.sampled_m = self.travelled_m;
        }
    }
}

fn turns_away(action: Action) -> bool {
    action == Action::Turn || action.speed() < 0.0
}

fn sample_s(f: &Frame) -> Option<f64> {
    let age = if let Sensed::Good(a) = f.age_ms {
        a.max(0.0)
    } else {
        0.0
    };
    (f.t_ms - age)
        .is_finite()
        .then_some((f.t_ms - age) / 1000.0)
}

/// The decision and everything it has to remember.
pub struct Guard {
    pub(crate) machine: Machine,
    state: State,
    /// Issue time of the last approval that was in a frame of a running guard.
    used_approval: Option<f64>,
    pub(crate) blade_on: bool,
    reset_was_set: bool,
    last_t: Option<f64>,
    /// The longest the next frame may take: the silence limit of the machine, or without
    /// one the longest time between two frames so far.
    pub(crate) longest_step_s: f64,
    /// A silence has been noticed and nothing has arrived since.
    silence_noticed: bool,
    /// The last motion that was planned went backwards. A measured speed may lack its sign.
    pub(crate) planned_back: bool,
    /// The speed it may still have, positive forwards. Without a reading, what is left of the
    /// last speed that was allowed.
    pub(crate) coasting: f64,
    /// Speed in the last frame, positive forwards.
    last_rolling: f64,
    plain_rolling: f64,
    /// The same with a held machine standing, whatever is planned.
    held_rolling: f64,
    /// Last speed command allowed while no speed sensor reports.
    allowed_mps: f64,
    /// True until the first step or stop shows whether we joined mid-run.
    joining: bool,
    /// Planned speed in the last frame, positive forwards.
    last_plan: f64,
    ahead: Track,
    behind: Track,
    approach: Track,
    still_ahead: Still,
    still_behind: Still,
    known: Known,
    pub(crate) slope: Slope,
}

impl Default for Guard {
    fn default() -> Self {
        Self::new(Machine::MOWER)
    }
}

impl Guard {
    pub const fn new(machine: Machine) -> Self {
        Self {
            machine,
            state: State::Running,
            used_approval: None,
            blade_on: false,
            reset_was_set: machine.reset_needs_up,
            last_t: None,
            longest_step_s: if machine.max_silence_ms.is_finite() {
                machine.max_silence_ms / 1000.0
            } else {
                0.0
            },
            silence_noticed: false,
            planned_back: false,
            coasting: 0.0,
            last_rolling: 0.0,
            plain_rolling: 0.0,
            held_rolling: 0.0,
            allowed_mps: 0.0,
            joining: true,
            last_plan: 0.0,
            ahead: Track::NEW,
            behind: Track::NEW,
            approach: Track::NEW,
            still_ahead: Still::NEW,
            still_behind: Still::NEW,
            known: Known::NEW,
            slope: Slope::NEW,
        }
    }

    /// Stops for a frame that could not be read.
    pub fn unreadable(&mut self) -> Reason {
        self.silence_noticed = false;
        self.stop(f64::INFINITY);
        if self.state == State::StopButton {
            return Reason::StopButton;
        }
        Reason::Unreadable
    }

    /// Stops as unreadable, while keeping any safety-tightening state the frame carries.
    pub fn refuse(&mut self, f: &Frame) -> Reason {
        self.reset_was_set |= f.reset == Flag::Set;
        let ahead = f.t_ms.is_finite() && self.last_t.is_none_or(|t| f.t_ms > t);
        let dt = self.last_t.filter(|_| ahead).map(|t| (f.t_ms - t) / 1000.0);
        if f.stop_button == Flag::Set
            || dt.is_some_and(|d| d * 1000.0 > self.machine.max_silence_ms)
        {
            self.stop(f64::INFINITY);
        }
        if matches!(f.speed_mps, Sensed::Good(m) if m.abs() >= self.coasting.abs()) {
            self.coast(f, None);
        }
        if ahead {
            self.last_t = Some(f.t_ms);
            self.slope.follow(f.t_ms, f.slope_deg);
            let (mut capped, own) = (*f, f.action.speed());
            if own.abs() > self.allowed_mps.abs() || own * self.allowed_mps < 0.0 {
                capped.action = Action::Sound;
            }
            let (ah, sah, bh) = (self.ahead, self.still_ahead, self.behind);
            let (sbh, ap) = (self.still_behind, self.approach);
            let _ = self.follow(&capped, dt);
            if !matches!(f.range_m, Sensed::Good(_)) {
                (self.ahead, self.still_ahead) = (ah, sah);
            }
            if !matches!(f.rear_m, Sensed::Good(_)) {
                (self.behind, self.still_behind) = (bh, sbh);
            }
            if !matches!(f.approach_m, Sensed::Good(_)) {
                self.approach = ap;
            }
        }
        if let Some(s) = dt {
            let cap = if self.machine.max_silence_ms.is_finite() {
                self.machine.max_silence_ms / 1000.0
            } else {
                UNBOUNDED_STEP_S
            };
            self.longest_step_s = self.longest_step_s.max(s.min(cap));
        }
        let _ = self.known.missing(f, false);
        let reason = self.unreadable();
        if f.stop_button == Flag::Set {
            self.state = State::StopButton;
        }
        reason
    }

    /// Call from a timer that does not depend on the planner. Silence is a stop. An approval
    /// has to be newer than the moment the silence was noticed, not than the latest call.
    pub fn check_alive(&mut self, now_ms: f64) -> Result<(), Reason> {
        match self.last_t {
            Some(t) if now_ms.is_nan() || now_ms - t > self.machine.max_silence_ms => {
                if !self.silence_noticed {
                    self.stop(now_ms);
                    // A time that is no number cannot date the silence.
                    self.silence_noticed = !now_ms.is_nan();
                }
                Err(Reason::Silence)
            }
            _ => Ok(()),
        }
    }

    /// Answers one frame. After a stop, only a person at the machine restarts it.
    /// A gap between two frames is a silence, also when no timer noticed it.
    pub fn decide(&mut self, f: &Frame) -> Result<(), Reason> {
        self.silence_noticed = false;
        let mut gap = false;
        if let (State::Running, Some(last)) = (self.state, self.last_t) {
            gap = f.t_ms - last > self.machine.max_silence_ms;
            if gap {
                self.stop(last + self.machine.max_silence_ms);
            }
        }
        if self.state == UNDATED && self.last_t.is_none_or(|last| f.t_ms > last) {
            self.state = State::Waiting { since_ms: f.t_ms };
        }
        let pressed = f.stop_button == Flag::Set;
        let reset_now = f.reset == Flag::Set && !self.reset_was_set && !pressed;
        match f.reset {
            Flag::Set => self.reset_was_set = true,
            Flag::Clear => self.reset_was_set = false,
            Flag::Absent => {}
        }
        if pressed {
            self.state = State::StopButton;
        }
        let objection = self.objection(f, reset_now);
        if f.action == Action::BladeOff {
            self.blade_on = false;
        }
        if self.state == State::StopButton && !(reset_now && objection.is_none()) {
            self.blade_on = false;
            self.joining = false;
            return Err(Reason::StopButton);
        }
        if let Some(reason) = objection {
            let stop_ms = match f.approval {
                _ if reason == Reason::TimeWentBack => f64::INFINITY,
                Some(a) if a.issued_ms <= f.t_ms + CLOCK_TOLERANCE_MS => f.t_ms.max(a.issued_ms),
                _ => f.t_ms,
            };
            self.stop(stop_ms);
            return Err(reason);
        }
        if gap {
            // The planner has to hear of it, also when an approval came with this frame.
            return Err(Reason::Silence);
        }
        if let State::Waiting { since_ms } = self.state {
            let approved = f
                .approval
                .is_some_and(|a| a.at_machine && a.issued_ms > since_ms && !self.is_used(&a));
            if !(approved || reset_now) {
                return Err(Reason::WaitingForPerson);
            }
        }
        self.state = State::Running;
        let own = f.action.speed();
        self.allowed_mps = own;
        if f.speed_mps == Sensed::Absent && own.abs() >= self.coasting.abs() {
            self.coasting = own;
        }
        if turns_away(f.action) {
            // Only a move that was allowed takes the mower away from an edge.
            self.known.forget_edge();
        }
        if let Some(a) = f.approval {
            self.used_approval = Some(a.issued_ms);
        }
        if f.action == Action::BladeOn {
            self.blade_on = true;
        }
        Ok(())
    }

    fn stop(&mut self, t_ms: f64) {
        self.blade_on = false;
        self.joining = false;
        if self.state != State::StopButton {
            // A late frame must not move the stop back, or an older approval would count.
            let since_ms = match self.state {
                State::Waiting { since_ms } if since_ms > t_ms => since_ms,
                _ => t_ms,
            };
            self.state = State::Waiting { since_ms };
        }
    }

    fn is_used(&self, approval: &Approval) -> bool {
        self.used_approval == Some(approval.issued_ms)
    }

    /// The first thing that speaks against going on with this frame.
    fn objection(&mut self, f: &Frame, reset_now: bool) -> Option<Reason> {
        use Reason::*;
        let dt = self.last_t.map(|t| (f.t_ms - t) / 1000.0);
        let backwards = !f.t_ms.is_finite() || dt.is_some_and(|d| d <= 0.0);
        if f.t_ms.is_finite() {
            // Also a clock that started again. Approvals of the old clock restart nothing, and
            // the reset button always works.
            self.last_t = Some(f.t_ms);
        }
        let closing = self.follow(f, dt.filter(|_| !backwards));
        if let Some(step_s) = dt.filter(|_| !backwards) {
            let limit_s = if self.machine.max_silence_ms.is_finite() {
                self.machine.max_silence_ms / 1000.0
            } else {
                UNBOUNDED_STEP_S
            };
            self.longest_step_s = self.longest_step_s.max(step_s.min(limit_s));
        }
        if !backwards {
            self.slope.follow(f.t_ms, f.slope_deg);
        }
        self.coast(f, dt.filter(|_| !backwards));
        let silent = self.known.missing(f, turns_away(f.action));
        // An approval that already started this run may stay attached. It grants nothing
        // new, so its age is no objection.
        let leftover = (self.state == State::Running || reset_now)
            && f.approval.is_some_and(|a| self.is_used(&a));
        let refused = f.approval.is_some_and(|a| {
            let age_ms = f.t_ms - a.issued_ms;
            // Only a restart needs a person who acted just now. A run may carry its old approval.
            let too_old = self.state != State::Running && age_ms > MAX_APPROVAL_AGE_MS;
            !a.valid || too_old || age_ms.is_nan() || age_ms < -CLOCK_TOLERANCE_MS
        });
        // A machine that still rolls moves, whatever is planned.
        let moves = self.coasting.abs() > ROLLING_MPS
            || matches!(f.action, Action::Drive(_) | Action::Turn | Action::Dock(_));
        let set = |flag: Flag, reason: Reason| (flag == Flag::Set).then_some(reason);
        if !self.machine.is_usable() {
            return Some(BadSettings);
        }
        if f.action == Action::Unknown || !f.action.speed().is_finite() {
            return Some(UnknownCommand);
        }
        if backwards {
            return Some(TimeWentBack);
        }
        set(f.untrusted, Untrusted)
            .or_else(|| set(f.link_lost, LinkLost))
            .or_else(|| (!leftover && refused).then_some(BadApproval))
            .or_else(|| set(f.sensor_fault, SensorFault))
            .or_else(|| set(f.person, Person))
            .or_else(|| set(f.contact, Contact))
            .or_else(|| set(f.lifted, Lifted))
            .or_else(|| set(f.cover_open, CoverOpen))
            .or_else(|| set(f.out_of_bounds, OutOfBounds))
            .or_else(|| set(f.blade_zone_unsafe, BladeZone))
            .or_else(|| set(f.voice_stop, VoiceStop))
            .or_else(|| {
                let blade =
                    f.action == Action::BladeOn || (self.blade_on && f.action != Action::BladeOff);
                // Without its measured speed the mower may still roll.
                let speed_lost = silent.is(Kind::Speed) || f.speed_mps == Sensed::Bad;
                if !(moves || blade || speed_lost) {
                    return None;
                }
                if silent.any() {
                    return Some(SensorFault);
                }
                self.motion_objection(f, closing, moves, blade)
            })
    }

    /// Follows the speed. A machine that does not measure it brakes as well as the rules assume.
    fn coast(&mut self, f: &Frame, dt: Option<f64>) {
        if let Sensed::Good(measured) = f.speed_mps {
            self.coasting = measured;
        } else {
            let lost = self.braking_mps2(f, self.coasting < 0.0).max(0.0) * dt.unwrap_or(0.0);
            self.coasting = (self.coasting.abs() - lost)
                .max(0.0)
                .copysign(self.coasting);
        }
    }

    /// Follows the distances, and notes a range that stays still while we drive.
    fn follow(&mut self, f: &Frame, dt: Option<f64>) -> Closing {
        let own = f.action.speed();
        if matches!(f.action, Action::Drive(_) | Action::Turn | Action::Dock(_)) {
            self.planned_back = own < 0.0;
        }
        // While stopped we stand, whatever the planner asks for.
        let driven = if self.state == State::Running {
            own
        } else {
            0.0
        };
        self.follow_still(f, driven, dt.unwrap_or(0.0));
        // While slowing down we are still faster than the plan says.
        let rolling = match f.speed_mps {
            Sensed::Good(m) => {
                self.joining = false;
                m
            }
            _ => self.pace(f, driven, dt.unwrap_or(0.0)),
        };
        // Between two frames we were as fast as in the first one, if we are braking.
        let before = core::mem::replace(&mut self.last_rolling, rolling);
        // A plan does not say how fast we are. The sensor does, perhaps without its sign.
        let signed = |speed: f64| {
            if self.planned_back {
                -speed.abs()
            } else {
                speed
            }
        };
        let good = matches!(f.speed_mps, Sensed::Good(_));
        let sides = |now: f64, before: f64| {
            (
                now.max(before),
                if good {
                    -signed(now).min(signed(before))
                } else {
                    -now.min(before)
                },
            )
        };
        let (forwards, backwards) = sides(rolling, before);
        let before_plan = core::mem::replace(&mut self.last_plan, own);
        let (pf, pb) = (own.max(before_plan), -own.min(before_plan));
        let cautious = self.state != State::Running || f.action == Action::BladeOn;
        let s = sample_s(f);
        let plain = if let Sensed::Good(m) = f.speed_mps {
            m
        } else {
            own
        };
        let (pfw, pbw) = sides(plain, core::mem::replace(&mut self.plain_rolling, plain));
        let held = if good { plain } else { driven };
        let (hfw, hbw) = sides(held, core::mem::replace(&mut self.held_rolling, held));
        let (ahead, behind) = ([pfw, hfw], [pbw, hbw]);
        let either = [pfw.max(pbw), hfw.max(hbw)];
        let all = (forwards.max(backwards), pf.max(pb));
        Closing {
            ahead: self
                .ahead
                .closing(f.range_m, (forwards, pf), s, dt, cautious, ahead),
            behind: self
                .behind
                .closing(f.rear_m, (backwards, pb), s, dt, cautious, behind),
            approach: self
                .approach
                .closing(f.approach_m, all, s, dt, cautious, either),
        }
    }

    fn pace(&mut self, f: &Frame, driven: f64, step_s: f64) -> f64 {
        if self.joining && step_s > 0.0 {
            self.joining = false;
            let r = if self.allowed_mps < 0.0 {
                &self.behind
            } else {
                &self.ahead
            };
            let d = if self.allowed_mps < 0.0 {
                f.rear_m
            } else {
                f.range_m
            };
            if r.rate(d, sample_s(f), step_s)
                .is_some_and(|v| (v - self.allowed_mps.abs()).abs() <= 0.05)
            {
                self.last_rolling = self.allowed_mps;
            }
        }
        if self.state != State::Running {
            return 0.0;
        }
        let before = self.last_rolling;
        let same_way = (before == 0.0 || driven.signum() == before.signum())
            && (self.allowed_mps == 0.0 || driven.signum() == self.allowed_mps.signum());
        let cap = if same_way {
            self.allowed_mps.abs().min(driven.abs())
        } else {
            0.0
        };
        if same_way && cap >= before.abs() {
            (before.abs() + MAX_ACCEL_MPS2 * step_s)
                .min(cap)
                .copysign(driven)
        } else {
            driven
        }
    }

    fn follow_still(&mut self, f: &Frame, driven: f64, dt: f64) {
        let reach_m = if self.machine.reach_m.is_finite() {
            self.machine.reach_m
        } else {
            UNKNOWN_REACH_M
        };
        let s = (dt > 0.0).then(|| sample_s(f)).flatten();
        self.still_ahead
            .follow(f.range_m, s, driven.max(0.0), dt, reach_m);
        self.still_behind
            .follow(f.rear_m, s, (-driven).max(0.0), dt, reach_m);
    }

    /// Distance driven while the range in that direction stayed the same.
    pub(crate) fn driven_blind_m(&self, backwards: bool) -> f64 {
        self.still(backwards).travelled_m
    }

    /// The part of that distance which the age of the reading does not cover.
    pub(crate) fn sampled_blind_m(&self, backwards: bool) -> f64 {
        self.still(backwards).sampled_m
    }

    fn still(&self, backwards: bool) -> &Still {
        if backwards {
            &self.still_behind
        } else {
            &self.still_ahead
        }
    }
}
