//! Follows a distance from frame to frame.

use crate::frame::Sensed;

/// Below this a reading step of one centimetre looks like motion.
const MIN_RUNNER_MPS: f64 = 0.2;
/// Up to a running person, one step is believed at once.
const MAX_RUNNER_MPS: f64 = 4.0;
/// Up to a charging dog, two steps in a row are believed.
const MAX_ANIMAL_MPS: f64 = 12.0;

/// One distance reading over time.
#[derive(Clone, Copy)]
pub(crate) struct Track {
    last: Option<f64>,
    was_fast: bool,
}

impl Track {
    pub(crate) const NEW: Self = Self {
        last: None,
        was_fast: false,
    };

    /// How fast the thing comes closer by its own motion, from a new reading taken `dt`
    /// seconds after the last one. `own` is our speed towards it. Zero when nothing is believed.
    pub(crate) fn closing(&mut self, reading: Sensed, own: f64, dt: Option<f64>) -> f64 {
        let Sensed::Good(now) = reading else {
            *self = Self::NEW;
            return 0.0;
        };
        let (Some(before), Some(dt)) = (self.last.replace(now), dt) else {
            self.was_fast = false;
            return 0.0;
        };
        let speed = (before - now) / dt - own;
        let fast = speed > MAX_RUNNER_MPS && speed <= MAX_ANIMAL_MPS;
        let believed =
            (MIN_RUNNER_MPS..=MAX_RUNNER_MPS).contains(&speed) || (fast && self.was_fast);
        self.was_fast = fast;
        // A single jump means that something new came into view.
        if believed {
            speed
        } else {
            0.0
        }
    }
}
