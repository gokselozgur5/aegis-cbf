//! The state of the guard: running, waiting for a person, or held by the stop button.

use crate::frame::{Action, Flag, Frame, Reason, Sensed};
use crate::machine::Machine;
use crate::track::Track;

/// Longest time without a frame before the guard stops.
const MAX_SILENCE_MS: f64 = 300.0;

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
    ahead: Track,
    behind: Track,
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
            ahead: Track::NEW,
            behind: Track::NEW,
        }
    }

    /// Stops for a frame that could not be read.
    pub fn unreadable(&mut self) -> Reason {
        self.stop(self.last_t.unwrap_or(f64::NEG_INFINITY));
        if self.state == State::StopButton {
            return Reason::StopButton;
        }
        Reason::Unreadable
    }

    /// Call from a timer that does not depend on the planner. Silence is a stop.
    pub fn check_alive(&mut self, now_ms: f64) -> Result<(), Reason> {
        match self.last_t {
            Some(t) if now_ms.is_nan() || now_ms - t > MAX_SILENCE_MS => {
                self.stop(now_ms);
                Err(Reason::Silence)
            }
            _ => Ok(()),
        }
    }

    /// Answers one frame. After a stop, only a person at the machine restarts it.
    pub fn decide(&mut self, f: &Frame) -> Result<(), Reason> {
        let pressed = f.stop_button == Flag::Set;
        let reset_now = f.reset == Flag::Set && !self.reset_was_set && !pressed;
        self.reset_was_set = f.reset == Flag::Set;
        if pressed {
            self.state = State::StopButton;
        }
        let objection = self.objection(f);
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
                .is_some_and(|a| a.at_machine && a.issued_ms > since_ms);
            if !(approved || reset_now) {
                return Err(Reason::WaitingForPerson);
            }
        }
        self.state = State::Running;
        if let Some(a) = f.approval {
            if a.valid {
                self.used_approval = Some(a.issued_ms);
            }
        }
        if f.action == Action::BladeOn {
            self.blade_on = true;
        }
        Ok(())
    }

    fn stop(&mut self, t_ms: f64) {
        self.blade_on = false;
        if self.state != State::StopButton {
            self.state = State::Waiting { since_ms: t_ms };
        }
    }

    /// The first thing that speaks against going on with this frame.
    fn objection(&mut self, f: &Frame) -> Option<Reason> {
        use Reason::*;
        let dt = self.last_t.map(|t| (f.t_ms - t) / 1000.0);
        let backwards = dt.is_some_and(|d| d.is_nan() || d <= 0.0);
        if !backwards {
            self.last_t = Some(f.t_ms);
        }
        let closing = self.follow(f, dt.filter(|_| !backwards));
        // An approval that already started this run may stay attached. It grants nothing
        // new, so its age is no objection.
        let used = self.state == State::Running
            && f.approval
                .is_some_and(|a| self.used_approval == Some(a.issued_ms));
        let moves = matches!(f.action, Action::Drive(_) | Action::Turn | Action::Dock(_));
        let set = |flag: Flag, reason: Reason| (flag == Flag::Set).then_some(reason);
        if f.action == Action::Unknown {
            return Some(UnknownCommand);
        }
        if backwards {
            return Some(TimeWentBack);
        }
        set(f.untrusted, Untrusted)
            .or_else(|| set(f.link_lost, LinkLost))
            .or_else(|| (!used && f.approval.is_some_and(|a| !a.valid)).then_some(BadApproval))
            .or_else(|| set(f.sensor_fault, SensorFault))
            .or_else(|| set(f.person, Person))
            .or_else(|| set(f.contact, Contact))
            .or_else(|| set(f.lifted, Lifted))
            .or_else(|| set(f.cover_open, CoverOpen))
            .or_else(|| set(f.out_of_bounds, OutOfBounds))
            .or_else(|| set(f.blade_zone_unsafe, BladeZone))
            .or_else(|| {
                (moves || f.action == Action::BladeOn)
                    .then(|| self.motion_objection(f, closing))
                    .flatten()
            })
    }

    /// Follows the distances from the last frame to this one.
    fn follow(&mut self, f: &Frame, dt: Option<f64>) -> Closing {
        let own = f.action.speed();
        // While slowing down we are still faster than the plan says.
        let rolling = match f.speed_mps {
            Sensed::Good(m) => m,
            _ => own,
        };
        Closing {
            ahead: self.ahead.closing(f.range_m, own.max(rolling), dt),
            behind: self.behind.closing(f.rear_m, (-own).max(-rolling), dt),
        }
    }
}
