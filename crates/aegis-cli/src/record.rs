//! CSV export of offline simulation decisions.

use crate::scenario::Scenario;
use std::{
    error::Error,
    fmt,
    io::{self, Write},
};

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

/// Writes one CSV row per decision in input order and flushes the destination.
///
/// The header and column order are fixed. Actions are bracketed numeric arrays
/// in quoted CSV fields. Solver statuses are quoted verbatim with doubled quotes.
/// Time and margins use round-trip decimal formatting. Records use CRLF endings.
pub fn write_csv(
    mut output: impl Write,
    scenario: &Scenario,
    records: &[SimulationRecord<'_>],
) -> Result<(), RecordError> {
    let (_, limit) = scenario.time_settings();
    if records.len() > limit {
        return Err(RecordError::StepBudgetExceeded { limit });
    }
    for (row, record) in records.iter().enumerate() {
        if record.margins.len() != scenario.constraints().0.len() {
            return Err(RecordError::InvalidRow {
                row,
                field: "margins",
            });
        }
    }
    output
        .write_all(b"time,minimum_margin,chosen_action,active_rows,solver_status\r\n")
        .map_err(RecordError::Io)?;
    for record in records {
        let minimum = record.margins.iter().copied().fold(f64::INFINITY, f64::min);
        write!(
            output,
            r#"{},{},"{:?}",{},"{}""#,
            record.time,
            minimum,
            record.chosen_action,
            record.active_rows,
            record.solver_status.replace('"', "\"\""),
        )
        .map_err(RecordError::Io)?;
        output.write_all(b"\r\n").map_err(RecordError::Io)?;
    }
    output.flush().map_err(RecordError::Io)
}
