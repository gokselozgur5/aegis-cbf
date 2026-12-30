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
    /// A machine with a blade under it may not turn without knowing what is in front.
    pub turn_needs_range: bool,
}

impl Machine {
    /// The strict settings of a mower.
    pub const MOWER: Self = Self {
        top_speed_mps: 1.5,
        reach_m: 4.0,
        dry_brake_mps2: 3.0,
        wet_brake_mps2: 1.5,
        unknown_weather_brake_mps2: 1.5,
        turn_needs_range: true,
    };

    /// For a caller that cannot name its machine. No speed cap and no known reach, and the
    /// ground counts as dry when the weather is unknown. Less strict than `MOWER`.
    pub const UNNAMED: Self = Self {
        top_speed_mps: f64::INFINITY,
        reach_m: f64::INFINITY,
        unknown_weather_brake_mps2: 3.0,
        turn_needs_range: false,
        ..Self::MOWER
    };
}
