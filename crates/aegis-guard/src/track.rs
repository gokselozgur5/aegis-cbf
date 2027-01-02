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
/// Sample times within one millisecond belong to the same range measurement.
pub(crate) const SAME_SAMPLE_S: f64 = 0.001;

/// A floor under the closing speed of sample times: what frame times alone say, for one way of
/// telling our own speed. Holds the last range and the last step.
#[derive(Clone, Copy)]
struct Floor(Option<f64>, Option<f64>);

impl Floor {
    fn closing(&mut self, r: Sensed, own: f64, dt: Option<f64>) -> f64 {
        let Sensed::Good(now) = r else {
            (self.0, self.1) = (None, None);
            return 0.0;
        };
        let Some((before, dt)) = self.0.replace(now).zip(dt) else {
            self.1 = None;
            return 0.0;
        };
        let speed = (before - now) / dt - own;
        let e = self.1.replace(speed);
        let big = speed > MAX_RUNNER_MPS && speed <= MAX_ANIMAL_MPS;
        let ran = e.is_some_and(|e| (SURE_RUNNER_MPS..=MAX_ANIMAL_MPS).contains(&e));
        let mean = 0.5 * (speed + e.unwrap_or(0.0));
        let calm = speed.abs() <= MAX_RUNNER_MPS && e.is_some_and(|e| e.abs() <= MAX_RUNNER_MPS);
        if (SURE_RUNNER_MPS..=MAX_RUNNER_MPS).contains(&speed) || (big && ran) {
            speed
        } else if calm && mean >= MIN_RUNNER_MPS {
            mean
        } else {
            0.0
        }
    }
}

/// One distance reading over time.
#[derive(Clone, Copy)]
pub(crate) struct Track {
    /// One floor with the speed the frame tells, one with a held machine standing.
    floors: [Floor; 2],
    last: Option<(f64, f64)>,
    last_speed: Option<f64>,
    closing: f64,
    own_peak: f64,
    repeated_own: Option<f64>,
}

impl Track {
    pub(crate) const NEW: Self = Self {
        last: None,
        last_speed: None,
        closing: 0.0,
        own_peak: 0.0,
        repeated_own: None,
        floors: [Floor(None, None); 2],
    };

    /// Raw closing rate in m/s between the last sample and `r`, before taking our speed off.
    pub(crate) fn rate(&self, r: Sensed, sample_s: Option<f64>, fdt: f64) -> Option<f64> {
        let (Sensed::Good(now), Some((bs, before)), Some(s)) = (r, self.last, sample_s) else {
            return None;
        };
        let ds = s - bs;
        (ds.abs() > SAME_SAMPLE_S || (before - now).abs() > 1e-6)
            .then_some((before - now) / if ds > SAME_SAMPLE_S { ds } else { fdt })
    }

    /// How fast the thing comes closer by its own motion, from a reading sampled at `sample_s`.
    pub(crate) fn closing(
        &mut self,
        r: Sensed,
        own: (f64, f64),
        sample_s: Option<f64>,
        dt: Option<f64>,
        cautious: bool,
        floor_own: [f64; 2],
    ) -> f64 {
        let mut floors = self.floors;
        let told = floors[0].closing(r, floor_own[0], dt);
        let held = floors[1].closing(r, floor_own[1], dt);
        let now = self.sampled(r, own, sample_s, dt, cautious);
        self.floors = floors;
        now.max(told).max(held)
    }

    fn sampled(
        &mut self,
        r: Sensed,
        own: (f64, f64),
        sample_s: Option<f64>,
        dt: Option<f64>,
        cautious: bool,
    ) -> f64 {
        let Sensed::Good(now) = r else {
            *self = Self::NEW;
            return 0.0;
        };
        let (Some((before_s, before)), Some(s), Some(fdt)) = (self.last, sample_s, dt) else {
            *self = Self {
                last: sample_s.map(|s| (s, now)),
                ..Self::NEW
            };
            return 0.0;
        };
        let ds = s - before_s;
        if ds.abs() <= SAME_SAMPLE_S && (before - now).abs() <= 1e-6 {
            self.own_peak = self.own_peak.max(own.0);
            if self.last_speed.is_none() {
                self.repeated_own = Some(own.0);
            }
            return self.closing;
        }
        self.last = Some((s, now));
        let rate = (before - now) / if ds > SAME_SAMPLE_S { ds } else { fdt };
        let speed = rate - self.own_peak.max(own.0);
        let at_plan = (before - now) / fdt - own.1.max(own.0);
        let rep = self.repeated_own.take();
        self.own_peak = 0.0;
        self.closing = self.step(speed, at_plan, rep, cautious);
        self.closing
    }

    fn step(&mut self, speed: f64, at_plan: f64, rep_own: Option<f64>, cautious: bool) -> f64 {
        let earlier = self
            .last_speed
            .replace(speed)
            .or_else(|| rep_own.map(|o| -o));
        if (SURE_RUNNER_MPS..=MAX_RUNNER_MPS).contains(&speed) {
            return speed;
        }
        let animal = |x: f64| x > MAX_RUNNER_MPS && x <= MAX_ANIMAL_MPS;
        if cautious && animal(speed) {
            return speed;
        }
        if speed > MAX_RUNNER_MPS && (SURE_RUNNER_MPS..=MAX_RUNNER_MPS).contains(&at_plan) {
            return MAX_RUNNER_MPS;
        }
        let Some(earlier) = earlier else {
            return 0.0;
        };
        // A runner who was surely running a step ago may pass the limit of a person.
        if animal(speed) && (SURE_RUNNER_MPS..=MAX_ANIMAL_MPS).contains(&earlier) {
            return speed;
        }
        let capped = if speed > MAX_RUNNER_MPS && at_plan.abs() <= MAX_RUNNER_MPS {
            MAX_RUNNER_MPS
        } else {
            speed
        };
        let mean = 0.5 * (capped + earlier);
        let no_jump = capped.abs() <= MAX_RUNNER_MPS && earlier.abs() <= MAX_RUNNER_MPS;
        if no_jump && mean >= MIN_RUNNER_MPS {
            mean
        } else {
            0.0
        }
    }
}
