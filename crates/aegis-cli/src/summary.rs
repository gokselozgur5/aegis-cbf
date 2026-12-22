//! Consecutive solver status episodes in offline simulation records.

use crate::record::SimulationRecord;

/// A contiguous run of simulation records with the same solver status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Episode<'a> {
    /// Solver status shared by every record in the episode.
    pub status: &'a str,
    /// Zero-based index of the first sample in input order.
    pub begin_sample: usize,
    /// Zero-based index of the last sample, inclusive.
    pub end_sample: usize,
}

/// Groups adjacent records with exactly equal solver status in input order.
///
/// Each record belongs to one episode. Empty input yields no episodes.
pub fn summarize<'a>(records: &[SimulationRecord<'a>]) -> Vec<Episode<'a>> {
    let mut begin_sample = 0;
    records
        .chunk_by(|left, right| left.solver_status == right.solver_status)
        .map(|run| {
            let episode = Episode {
                status: run[0].solver_status,
                begin_sample,
                end_sample: begin_sample + run.len() - 1,
            };
            begin_sample += run.len();
            episode
        })
        .collect()
}
