//! What the guard is told about the machine it sits on. The rules are the same for all.

use crate::braking;

/// Tilted more than this, no machine drives.
pub(crate) const MAX_TILT_DEG: f64 = 25.0;

/// The limits of one machine. Assumptions until they are measured on the real one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    pub top_speed_mps: f64,
    /// Longest distance the range sensor can report. Infinite when it is not known.
    pub reach_m: f64,
    pub dry_brake_mps2: f64,
    pub wet_brake_mps2: f64,
    /// Braking to count on when no reading tells the weather.
    pub unknown_weather_brake_mps2: f64,
    /// Never down a slope steeper than this. Infinite when none was tested: the braking left
    /// on the slope then decides alone.
    pub steepest_deg: f64,
    /// Longest time between two frames. Infinite when the machine does not say how often it reports.
    pub max_silence_ms: f64,
    /// A machine with a blade under it may not turn without knowing what is in front.
    pub turn_needs_range: bool,
    /// The reset button has to be seen up before its first press counts.
    pub reset_needs_up: bool,
}

/// False for zero, a negative number and NaN.
fn positive(x: f64) -> bool {
    x > 0.0
}

impl Machine {
    /// The strict settings of a mower.
    pub const MOWER: Self = Self {
        top_speed_mps: 1.5,
        reach_m: 4.0,
        // The lowest friction we found for wet grass, 0.17. A rain sensor does not see dew.
        dry_brake_mps2: 1.67,
        // No source: a little below the value above, until somebody measures it.
        wet_brake_mps2: 1.5,
        unknown_weather_brake_mps2: 1.5,
        steepest_deg: f64::INFINITY,
        max_silence_ms: 300.0,
        turn_needs_range: true,
        reset_needs_up: true,
    };

    /// For a caller that cannot name its machine. No speed cap and no known reach, and the
    /// ground counts as dry when the weather is unknown, it may turn without a range, and a
    /// first reset press counts without a prior up reading.
    /// Less strict than `MOWER`: never use it on a machine with a blade.
    pub const UNNAMED: Self = Self {
        top_speed_mps: f64::INFINITY,
        reach_m: f64::INFINITY,
        dry_brake_mps2: 3.0,
        wet_brake_mps2: 1.5,
        unknown_weather_brake_mps2: 3.0,
        steepest_deg: f64::INFINITY,
        max_silence_ms: f64::INFINITY,
        turn_needs_range: false,
        reset_needs_up: false,
    };

    /// A mower that was tested. `wet_brake_mps2` is the weakest braking measured on level wet
    /// grass; the guard takes the slope off by itself. It counts on dry ground too, because a
    /// rain sensor does not see dew. `steepest_deg` is the steepest slope on which the mower
    /// was seen to stop while driving down. Nothing when a test cannot give these values.
    pub fn measured(wet_brake_mps2: f64, steepest_deg: f64) -> Option<Self> {
        // More than 1 g needs more than wheels, and beyond the tilt limit nothing drives.
        let possible = positive(wet_brake_mps2)
            && wet_brake_mps2 <= 9.81
            && positive(steepest_deg)
            && steepest_deg <= MAX_TILT_DEG
            // It cannot have stopped there with less.
            && braking::left_on_slope(wet_brake_mps2, steepest_deg) >= braking::LEAST_MPS2;
        possible.then_some(Self {
            dry_brake_mps2: wet_brake_mps2,
            wet_brake_mps2,
            unknown_weather_brake_mps2: wet_brake_mps2,
            steepest_deg,
            ..Self::MOWER
        })
    }

    /// False when a setting cannot be true for any machine. The guard then never lets it go.
    pub fn is_usable(&self) -> bool {
        positive(self.top_speed_mps)
            && positive(self.reach_m)
            && positive(self.max_silence_ms)
            && positive(self.dry_brake_mps2)
            && positive(self.wet_brake_mps2)
            && positive(self.unknown_weather_brake_mps2)
            && positive(self.steepest_deg)
    }
}
