//! CSV export of offline simulation decisions.

use std::{error::Error, fmt, io};

/// One simulation decision and its constraint margins.
#[derive(Clone, Copy, Debug)]
pub struct SimulationRecord<'a> {
    /// Simulation time in seconds.
    pub time: f64,
    /// Margins in scenario constraint order.
    pub margins: &'a [f64],
    /// Chosen actuator command in scenario input order.
    pub chosen_action: &'a [f64],
    /// Number of active constraint rows.
    pub active_rows: usize,
    /// Solver outcome, including the reason for failure when available.
    pub solver_status: &'a str,
}

/// Failure to export a simulation record.
#[derive(Debug)]
pub enum RecordError {
    /// Invalid data in the zero-based input row.
    InvalidRow { row: usize, field: &'static str },
    /// The number of records exceeds the scenario step budget.
    StepBudgetExceeded { limit: usize },
    /// The output stream failed and may contain an incomplete CSV.
    Io(io::Error),
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRow { row, field } => write!(f, "invalid {field} in record {row}"),
            Self::StepBudgetExceeded { limit } => write!(f, "record count exceeds {limit} steps"),
            Self::Io(error) => write!(f, "could not write simulation CSV: {error}"),
        }
    }
}

impl Error for RecordError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}
