//! The state of the guard: running, waiting for a person, or held by the stop button.

use crate::frame::{Action, Approval, Flag, Frame, Kind, Reason, Sensed};
use crate::machine::Machine;
use crate::motion::ROLLING_MPS;
use crate::slope::Slope;
use crate::track::Track;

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

#[derive(Clone, Copy, PartialEq)]
enum State {
    Running,
    Waiting { since_ms: f64 },
    StopButton,
}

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
    range: Option<f64>,
    travelled_m: f64,
}

impl Still {
    const NEW: Self = Self {
        range: None,
        travelled_m: 0.0,
    };

    fn follow(&mut self, reading: Sensed, step_m: f64, reach_m: f64) {
        let Sensed::Good(now) = reading else {
            *self = Self::NEW;
            return;
        };
        let same = self.range.is_some_and(|r| (r - now).abs() <= SAME_RANGE_M);
        if same && now < reach_m * NEAR_REACH {
            self.travelled_m += step_m;
        } else {
            *self = Self {
                range: Some(now),
                travelled_m: 0.0,
            };
        }
    }
}

/// How many sensors reported each kind of reading before. One that no longer comes is silent.
#[derive(Clone, Copy)]
struct Known([u8; 6]);

/// Where the measured speed and the distance to an edge stand in `Known`.
const SPEED: usize = 0;
const EDGE: usize = 4;

impl Known {
    /// Notes what the frame carries, and says which kinds miss a sensor that reported before.
    fn missing(&mut self, f: &Frame) -> [bool; 6] {
        let came = |reading: Sensed| u8::from(reading != Sensed::Absent);
        let people = f.sensors.0[Kind::Person as usize].max(u8::from(f.person != Flag::Absent));
        let edges = f.sensors.0[Kind::Edge as usize].max(came(f.drop_m));
        let [speed, slope, tilt, rain] =
            [f.speed_mps, f.slope_deg, f.tilt_deg, f.rain_mm].map(came);
        let mut now = [speed, slope, tilt, rain, edges, people];
        let mut missing = [false; 6];
        for ((missing, known), now) in missing.iter_mut().zip(self.0).zip(now) {
            *missing = now < known;
        }
        // A detector that only speaks up for a person may be quiet. One that has said that
        // nobody is there reports all the time.
        if f.person != Flag::Clear {
            now[5] = 0;
        }
        // An edge may leave the view when the mower turns or drives back.
        if turns_away(f.action) {
            missing[EDGE] = false;
            now[EDGE] = 0;
        }
        for (known, now) in self.0.iter_mut().zip(now) {
            *known = now.max(*known);
        }
        missing
    }
}

fn turns_away(action: Action) -> bool {
    action == Action::Turn || action.speed() < 0.0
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
    /// A silence has been noticed and nothing has arrived since.
    silence_noticed: bool,
    /// The last motion that was planned went backwards. A measured speed may lack its sign.
    pub(crate) planned_back: bool,
    /// Speed in the last frame, positive forwards.
    last_rolling: f64,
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
            reset_was_set: false,
            last_t: None,
            silence_noticed: false,
            planned_back: false,
            last_rolling: 0.0,
            ahead: Track::NEW,
            behind: Track::NEW,
            approach: Track::NEW,
            still_ahead: Still::NEW,
            still_behind: Still::NEW,
            known: Known([0; 6]),
            slope: Slope::NEW,
        }
    }

    /// Stops for a frame that could not be read.
    pub fn unreadable(&mut self) -> Reason {
        self.silence_noticed = false;
        self.stop(self.last_t.unwrap_or(f64::NEG_INFINITY));
        if self.state == State::StopButton {
            return Reason::StopButton;
        }
        Reason::Unreadable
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
        if let (State::Running, Some(last)) = (self.state, self.last_t) {
            if f.t_ms - last > self.machine.max_silence_ms {
                self.stop(last + self.machine.max_silence_ms);
            }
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
            return Err(Reason::StopButton);
        }
        if let Some(reason) = objection {
            self.stop(f.t_ms);
            return Err(reason);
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
        if turns_away(f.action) {
            // Only a move that was allowed takes the mower away from an edge.
            self.known.0[EDGE] = 0;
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
        if !backwards {
            self.slope.follow(f.t_ms, f.slope_deg);
        }
        let silent = self.known.missing(f);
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
        let rolls = matches!(f.speed_mps, Sensed::Good(m) if m.abs() > ROLLING_MPS);
        let moves = rolls || matches!(f.action, Action::Drive(_) | Action::Turn | Action::Dock(_));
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
            .or_else(|| {
                let blade =
                    f.action == Action::BladeOn || (self.blade_on && f.action != Action::BladeOff);
                // Without its measured speed the mower may still roll.
                if !(moves || blade || silent[SPEED]) {
                    return None;
                }
                if silent.contains(&true) {
                    return Some(SensorFault);
                }
                self.motion_objection(f, closing, moves, blade)
            })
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
        self.follow_still(f, driven * dt.unwrap_or(0.0));
        // While slowing down we are still faster than the plan says.
        let rolling = match f.speed_mps {
            Sensed::Good(m) => m,
            _ => own,
        };
        // Between two frames we were as fast as in the first one, if we are braking.
        let before = core::mem::replace(&mut self.last_rolling, rolling);
        let forwards = own.max(rolling).max(before);
        let backwards = (-own).max(-rolling).max(-before);
        Closing {
            ahead: self.ahead.closing(f.range_m, forwards, dt),
            behind: self.behind.closing(f.rear_m, backwards, dt),
            approach: self
                .approach
                .closing(f.approach_m, forwards.max(backwards), dt),
        }
    }

    fn follow_still(&mut self, f: &Frame, step_m: f64) {
        let reach_m = if self.machine.reach_m.is_finite() {
            self.machine.reach_m
        } else {
            UNKNOWN_REACH_M
        };
        self.still_ahead.follow(f.range_m, step_m.max(0.0), reach_m);
        self.still_behind
            .follow(f.rear_m, (-step_m).max(0.0), reach_m);
    }

    /// Distance driven while the range in that direction stayed the same.
    pub(crate) fn driven_blind_m(&self, backwards: bool) -> f64 {
        if backwards {
            self.still_behind.travelled_m
        } else {
            self.still_ahead.travelled_m
        }
    }
}
