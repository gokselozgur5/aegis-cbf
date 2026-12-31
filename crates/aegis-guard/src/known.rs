//! Remembers which sensors have reported. One that no longer comes is silent.

use crate::frame::{Flag, Frame, Kind, Sensed, KINDS};

/// The most sensors of each kind that were in one frame.
#[derive(Clone, Copy)]
pub(crate) struct Known([u8; KINDS]);

/// Which kinds miss a sensor.
pub(crate) struct Silent([bool; KINDS]);

impl Silent {
    pub(crate) fn any(&self) -> bool {
        self.0.contains(&true)
    }

    pub(crate) fn is(&self, kind: Kind) -> bool {
        self.0.get(kind as usize) == Some(&true)
    }
}

/// The value or flag of each kind: whether it is there, and whether it is a warning. A sensor
/// that only speaks up to warn may be quiet, one that has said that all is well may not.
fn readings(f: &Frame) -> [(Kind, bool, bool); KINDS] {
    let value = |kind, reading: Sensed| (kind, reading != Sensed::Absent, false);
    let flag = |kind, flag: Flag| (kind, flag != Flag::Absent, flag == Flag::Set);
    [
        value(Kind::Range, f.range_m),
        value(Kind::Side, f.side_m),
        value(Kind::Speed, f.speed_mps),
        value(Kind::Limit, f.limit_mps),
        value(Kind::Slope, f.slope_deg),
        value(Kind::Tilt, f.tilt_deg),
        value(Kind::Rain, f.rain_mm),
        value(Kind::Edge, f.drop_m),
        flag(Kind::Person, f.person),
        (Kind::StopButton, false, f.stop_button == Flag::Set),
        flag(Kind::Lifted, f.lifted),
        flag(Kind::Contact, f.contact),
        flag(Kind::Cover, f.cover_open),
        flag(Kind::Blocked, f.blocked),
        flag(Kind::RearBlocked, f.rear_blocked),
        flag(Kind::SideBlocked, f.side_blocked),
        flag(Kind::Fault, f.sensor_fault),
        flag(Kind::Command, f.untrusted),
        flag(Kind::Link, f.link_lost),
        flag(Kind::Place, f.out_of_bounds),
    ]
}

impl Known {
    pub(crate) const NEW: Self = Self([0; KINDS]);

    /// Notes what the frame carries, and says what it misses. An edge may leave the view when
    /// the mower `turns_away`.
    pub(crate) fn missing(&mut self, f: &Frame, turns_away: bool) -> Silent {
        let mut silent = Silent([false; KINDS]);
        let counts = self.0.iter_mut().zip(f.sensors.0).zip(&mut silent.0);
        for (((known, counted), silent), (kind, there, warns)) in counts.zip(readings(f)) {
            let now = counted.max(u8::from(there));
            // A move that needs a range stops without any, so only one of several is silent here.
            let leaves = (kind == Kind::Edge && turns_away) || (kind == Kind::Range && now == 0);
            *silent = now < *known && !leaves;
            if !warns && !leaves {
                *known = now.max(*known);
            }
        }
        silent
    }

    /// The mower has moved away from the edge it saw.
    pub(crate) fn forget_edge(&mut self) {
        if let Some(known) = self.0.get_mut(Kind::Edge as usize) {
            *known = 0;
        }
    }
}
