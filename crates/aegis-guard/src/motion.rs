//! The rules for a planned motion and for starting the blade.

use crate::frame::{Action, Flag, Frame, Reason, Sensed};
use crate::guard::Guard;

/// Rounding of a sensor at the end of its reach.
pub(crate) const REACH_TOLERANCE: f64 = 1.05;
const MAX_AGE_MS: f64 = 100.0;
const MAX_TILT_DEG: f64 = 25.0;

impl Guard {
    pub(crate) fn motion_objection(&self, f: &Frame) -> Option<Reason> {
        use Reason::*;
        if let Err(reason) = self.reading_age_s(f) {
            return Some(reason);
        }
        if f.action == Action::BladeOn {
            return (f.blade_zone_unsafe != Flag::Clear).then_some(BladeZone);
        }
        (self.blade_on && f.blade_zone_unsafe != Flag::Clear).then_some(BladeZone)
    }

    /// The age of the readings in seconds, if they can be used at all.
    fn reading_age_s(&self, f: &Frame) -> Result<f64, Reason> {
        let bad = [
            f.age_ms,
            f.range_m,
            f.rear_m,
            f.side_m,
            f.approach_m,
            f.speed_mps,
            f.limit_mps,
            f.slope_deg,
            f.tilt_deg,
            f.rain_mm,
            f.drop_m,
        ]
        .contains(&Sensed::Bad);
        // A distance the sensor cannot measure is a broken sensor, not a clear lawn.
        let beyond = [f.range_m, f.rear_m]
            .iter()
            .any(|r| matches!(r, Sensed::Good(d) if *d > self.machine.reach_m * REACH_TOLERANCE));
        if bad || beyond {
            return Err(Reason::SensorFault);
        }
        if f.unknown_reading == Flag::Set {
            return Err(Reason::UnknownReading);
        }
        let age_s = match f.age_ms {
            Sensed::Good(a) if a <= MAX_AGE_MS => a / 1000.0,
            _ => return Err(Reason::OldReading),
        };
        match f.tilt_deg {
            Sensed::Good(t) if t.abs() > MAX_TILT_DEG => Err(Reason::Tilted),
            _ => Ok(age_s),
        }
    }
}
