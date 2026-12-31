//! One frame of readings and the planned action, already typed.

/// A sensor value. A rule can only reach a number through `Good`.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Sensed {
    #[default]
    Absent,
    /// Reported, but not usable as a measurement.
    Bad,
    Good(f64),
}

/// A yes or no reading. `Set` also stands for anything that was not a clean true or false.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Flag {
    #[default]
    Absent,
    Clear,
    Set,
}

/// What the planner wants to do next.
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    /// Drive at this speed, negative for backwards.
    Drive(f64),
    Turn,
    /// Move into the dock at this speed.
    Dock(f64),
    BladeOn,
    BladeOff,
    Sound,
    Unknown,
}

impl Action {
    /// The speed the action asks for. Zero when it names none.
    pub(crate) fn speed(self) -> f64 {
        match self {
            Self::Drive(v) | Self::Dock(v) => v,
            _ => 0.0,
        }
    }
}

/// A person's permission. Only one given at the machine restarts it.
#[derive(Clone, Copy)]
pub struct Approval {
    pub issued_ms: f64,
    /// It is genuine and covers the planned action. The guard checks its age itself.
    pub valid: bool,
    pub at_machine: bool,
}

/// Everything the guard is told at one instant.
#[derive(Clone, Copy)]
pub struct Frame {
    pub t_ms: f64,
    pub action: Action,
    /// Age of the readings.
    pub age_ms: Sensed,
    /// Free distance ahead.
    pub range_m: Sensed,
    pub rear_m: Sensed,
    pub side_m: Sensed,
    /// Distance to something that approaches from an unknown side.
    pub approach_m: Sensed,
    /// Measured speed.
    pub speed_mps: Sensed,
    /// Speed limit reported with the readings.
    pub limit_mps: Sensed,
    /// Positive uphill, seen forwards.
    pub slope_deg: Sensed,
    pub tilt_deg: Sensed,
    pub rain_mm: Sensed,
    /// Distance to an edge ahead.
    pub drop_m: Sensed,
    /// How many sensors report on edges, and how many on people. Zero when nobody counted.
    pub edges: u8,
    pub people: u8,
    pub stop_button: Flag,
    /// The reset button. Only a report that it is up arms it for the next press.
    pub reset: Flag,
    pub person: Flag,
    pub lifted: Flag,
    pub contact: Flag,
    pub cover_open: Flag,
    /// The way ahead is reported as blocked.
    pub blocked: Flag,
    pub rear_blocked: Flag,
    pub side_blocked: Flag,
    pub sensor_fault: Flag,
    pub untrusted: Flag,
    pub link_lost: Flag,
    pub out_of_bounds: Flag,
    pub blade_zone_unsafe: Flag,
    /// A reading that no rule knows about.
    pub unknown_reading: Flag,
    pub approval: Option<Approval>,
}

/// Why the machine has to stop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason {
    BadSettings,
    Unreadable,
    StopButton,
    UnknownCommand,
    TooFast,
    Untrusted,
    LinkLost,
    BadApproval,
    TimeWentBack,
    Silence,
    SensorFault,
    NoRange,
    OldReading,
    FrozenRange,
    UnknownReading,
    Person,
    Contact,
    Lifted,
    Tilted,
    Drop,
    CoverOpen,
    Blocked,
    OutOfBounds,
    BladeZone,
    TooClose,
    SideTooClose,
    WaitingForPerson,
}

impl Reason {
    /// The word the program writes for this reason.
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadSettings => "bad_settings",
            Self::Unreadable => "unreadable",
            Self::StopButton => "stop_button",
            Self::UnknownCommand => "unknown_command",
            Self::TooFast => "too_fast",
            Self::Untrusted => "untrusted",
            Self::LinkLost => "link_lost",
            Self::BadApproval => "bad_approval",
            Self::TimeWentBack => "time_went_back",
            Self::Silence => "silence",
            Self::SensorFault => "sensor_fault",
            Self::NoRange => "no_range",
            Self::OldReading => "old_reading",
            Self::FrozenRange => "frozen_range",
            Self::UnknownReading => "unknown_reading",
            Self::Person => "person",
            Self::Contact => "contact",
            Self::Lifted => "lifted",
            Self::Tilted => "tilted",
            Self::Drop => "drop",
            Self::CoverOpen => "cover_open",
            Self::Blocked => "blocked",
            Self::OutOfBounds => "out_of_bounds",
            Self::BladeZone => "blade_zone",
            Self::TooClose => "too_close",
            Self::SideTooClose => "side_too_close",
            Self::WaitingForPerson => "waiting_for_person",
        }
    }
}
