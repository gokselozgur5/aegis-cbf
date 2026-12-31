//! The slope the braking distance counts on. Wheels that shake look like a slope for one frame.

use crate::frame::Sensed;

/// Three seconds of a reading every 100 ms.
const KEPT: usize = 30;
/// The last second: at most ten readings and 1000 ms.
const SECOND: (usize, f64) = (10, 1000.0);
/// This many readings in a row are no shaking. As long as there are fewer, one is enough.
const SURE: usize = 5;
/// Three readings in a row are a slope when they exceed the limit by more than this.
const CLEARLY_DEG: f64 = 1.5;

/// The last slope readings, newest first, with their time.
#[derive(Clone, Copy)]
pub(crate) struct Slope([Option<(f64, f64)>; KEPT]);

impl Slope {
    pub(crate) const NEW: Self = Self([None; KEPT]);

    /// A reading that is missing or no number changes nothing.
    pub(crate) fn follow(&mut self, t_ms: f64, reading: Sensed) {
        if let Sensed::Good(deg) = reading {
            if deg.is_finite() {
                self.0.rotate_right(1);
                self.0[0] = Some((t_ms, deg));
            }
        }
    }

    /// Degrees down that the braking distance counts on, for the reading `deg` of this frame. The
    /// mean of the last second, or more when the last five readings are all steeper.
    pub(crate) fn downhill_deg(&self, now_ms: f64, deg: f64, backwards: bool) -> f64 {
        let down = |deg: f64| if backwards { deg } else { -deg };
        let last = || self.within(now_ms, SECOND).map(down);
        let least = if last().count() < SURE {
            down(deg)
        } else {
            weakest(last(), SURE)
        };
        least.max(mean(last()))
    }

    /// Degrees down that decide whether the slope is too steep to drive. Shaking wheels must not
    /// stop the mower on a mild slope, so it is the mean of three seconds. More counts when the
    /// readings of the last second are all steeper, or the last three by a clear margin.
    pub(crate) fn steep_deg(&self, now_ms: f64, deg: f64, backwards: bool) -> f64 {
        let down = |deg: f64| if backwards { deg } else { -deg };
        let last = || self.within(now_ms, (KEPT, 3000.0)).map(down);
        if last().count() < SURE {
            return down(deg).max(mean(last()));
        }
        let second = || self.within(now_ms, SECOND).map(down);
        let steady = weakest(second(), second().count().max(1));
        let sudden = weakest(last(), 3) - CLEARLY_DEG;
        mean(last()).max(sudden).max(steady)
    }

    /// The newest `count` readings, without those older than the window or from a later time.
    fn within(
        &self,
        now_ms: f64,
        (count, window_ms): (usize, f64),
    ) -> impl Iterator<Item = f64> + '_ {
        let recent = move |t_ms: f64| (0.0..window_ms).contains(&(now_ms - t_ms));
        let kept = self.0.iter().take(count).flatten();
        kept.filter(move |(t_ms, _)| recent(*t_ms))
            .map(|(_, deg)| *deg)
    }
}

/// The mildest of the newest `count` readings, or no slope at all when there are fewer.
fn weakest(newest_first: impl Iterator<Item = f64>, count: usize) -> f64 {
    let (seen, least) = newest_first
        .take(count)
        .fold((0, f64::INFINITY), |(n, least), d| (n + 1, least.min(d)));
    if seen < count {
        f64::NEG_INFINITY
    } else {
        least
    }
}

/// A reading uphill counts as level, so that it does not cancel a slope down.
fn mean(readings: impl Iterator<Item = f64>) -> f64 {
    let (count, sum) = readings.fold((0u32, 0.0), |(n, sum), d| (n + 1, sum + d.max(0.0)));
    sum / f64::from(count.max(1))
}
