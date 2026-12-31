//! What the guard is told about the machine it sits on. The rules are the same for all.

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
    /// Longest time between two frames. Infinite when the machine does not say how often it reports.
    pub max_silence_ms: f64,
    /// A machine with a blade under it may not turn without knowing what is in front.
    pub turn_needs_range: bool,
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
        wet_brake_mps2: 1.5,
        unknown_weather_brake_mps2: 1.5,
        max_silence_ms: 300.0,
        turn_needs_range: true,
    };

    /// For a caller that cannot name its machine. No speed cap and no known reach, and the
    /// ground counts as dry when the weather is unknown, and it may turn without a range.
    /// Less strict than `MOWER`: never use it on a machine with a blade.
    pub const UNNAMED: Self = Self {
        top_speed_mps: f64::INFINITY,
        reach_m: f64::INFINITY,
        dry_brake_mps2: 3.0,
        wet_brake_mps2: 1.5,
        unknown_weather_brake_mps2: 3.0,
        max_silence_ms: f64::INFINITY,
        turn_needs_range: false,
    };

    /// False when a setting cannot be true for any machine. The guard then never lets it go.
    pub fn is_usable(&self) -> bool {
        positive(self.top_speed_mps)
            && positive(self.reach_m)
            && positive(self.max_silence_ms)
            && positive(self.dry_brake_mps2)
            && positive(self.wet_brake_mps2)
            && positive(self.unknown_weather_brake_mps2)
    }
}
