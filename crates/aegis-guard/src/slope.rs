//! The slope the braking distance counts on. Wheels that shake look like a slope for one frame.

use crate::frame::Sensed;

const KEPT: usize = 10;
const WINDOW_MS: f64 = 1000.0;
/// This many readings in a row are no shaking.
const SURE: usize = 5;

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

    /// Degrees down in the direction of travel, for the reading `deg` of this frame. The mean of
    /// the last second, or more when the last five readings are all steeper. As long as there
    /// are fewer than five, one reading is enough.
    pub(crate) fn downhill_deg(&self, now_ms: f64, deg: f64, backwards: bool) -> f64 {
        let down = |deg: f64| if backwards { deg } else { -deg };
        let (mut count, mut sum, mut least) = (0, 0.0, f64::INFINITY);
        for (t_ms, deg) in self.0.iter().flatten() {
            if !(0.0..WINDOW_MS).contains(&(now_ms - t_ms)) {
                continue;
            }
            if count < SURE {
                least = least.min(down(*deg));
            }
            count += 1;
            // A reading uphill counts as level, so that it does not cancel a slope down.
            sum += down(*deg).max(0.0);
        }
        if count < SURE {
            least = down(deg);
        }
        least.max(sum / f64::from(count.max(1) as u32))
    }
}
