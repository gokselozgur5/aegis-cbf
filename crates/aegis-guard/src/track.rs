//! Follows a distance from frame to frame.

use crate::frame::Sensed;

/// Below this a reading step of one centimetre looks like motion.
const MIN_RUNNER_MPS: f64 = 0.2;
/// From here on one step is believed at once. The noise of a range sensor looks like a slower
/// one, so there the mean of two steps counts.
const SURE_RUNNER_MPS: f64 = 1.0;
/// A running person.
const MAX_RUNNER_MPS: f64 = 4.0;
/// Up to a charging dog, two steps in a row are believed. A single jump means that something
/// new came into view.
const MAX_ANIMAL_MPS: f64 = 12.0;

/// One distance reading over time.
#[derive(Clone, Copy)]
pub(crate) struct Track {
    last: Option<f64>,
    last_speed: Option<f64>,
}

impl Track {
    pub(crate) const NEW: Self = Self {
        last: None,
        last_speed: None,
    };

    /// How fast the thing comes closer by its own motion, from a new reading taken `dt`
    /// seconds after the last one. `own` is our speed towards it. Zero when nothing is believed.
    pub(crate) fn closing(&mut self, reading: Sensed, own: f64, dt: Option<f64>) -> f64 {
        let Sensed::Good(now) = reading else {
            *self = Self::NEW;
            return 0.0;
        };
        let (Some(before), Some(dt)) = (self.last.replace(now), dt) else {
            self.last_speed = None;
            return 0.0;
        };
        let speed = (before - now) / dt - own;
        let earlier = self.last_speed.replace(speed);
        if (SURE_RUNNER_MPS..=MAX_RUNNER_MPS).contains(&speed) {
            return speed;
        }
        let Some(earlier) = earlier else {
            return 0.0;
        };
        let animal = |x: f64| x > MAX_RUNNER_MPS && x <= MAX_ANIMAL_MPS;
        // A runner who was surely running a step ago may pass the limit of a person.
        if animal(speed) && (SURE_RUNNER_MPS..=MAX_ANIMAL_MPS).contains(&earlier) {
            return speed;
        }
        let mean = 0.5 * (speed + earlier);
        let no_jump = speed.abs() <= MAX_RUNNER_MPS && earlier.abs() <= MAX_RUNNER_MPS;
        if no_jump && mean >= MIN_RUNNER_MPS {
            mean
        } else {
            0.0
        }
    }
}
