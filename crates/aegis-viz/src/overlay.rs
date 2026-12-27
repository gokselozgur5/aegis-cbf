use std::collections::VecDeque;
use std::num::NonZeroUsize;

use crate::Selection;

/// One exported step of a transition sequence.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The replay time of the step.
    ///
    /// Callers who need every run reachable by time through
    /// [`inspect`](crate::inspect) must keep it increasing across a reset.
    pub time: f64,
    pub active_row_ids: Vec<u32>,
    /// Set on the first frame that follows a reset.
    pub after_reset: bool,
    /// The exported state position of that step.
    ///
    /// A component that is not finite keeps the frame out of the trajectory.
    pub position: [f64; 3],
}

/// The display color of a row, as red, green and blue.
///
/// It depends on the row identifier only.
///
/// Rows less than 1530 identifiers apart get different colors, and rows
/// exactly 1530 apart share one.
fn row_color(row_id: u32) -> [u8; 3] {
    // 83 has no common factor with the 1530 steps of the hue circle.
    let hue = (u64::from(row_id) * 83) % 1530;
    [0, 1020, 510].map(|shift| {
        let position = (hue + shift) % 1530;
        let distance = position.min(1530 - position);
        distance.saturating_sub(255).min(255) as u8
    })
}

/// A bounded history of frames and the one currently shown.
#[derive(Clone, Debug)]
pub struct Overlay {
    capacity: NonZeroUsize,
    /// Each frame with the number of resets pushed up to it.
    frames: VecDeque<(u64, Frame)>,
    shown: usize,
    resets: u64,
    /// The selection and the reset count of the frame it was made on.
    selected: Option<(u64, Selection)>,
}

impl Overlay {
    pub fn new(capacity: NonZeroUsize) -> Self {
        Self {
            capacity,
            frames: VecDeque::new(),
            shown: 0,
            resets: 0,
            selected: None,
        }
    }

    /// Appends a frame, dropping the oldest one when the history is full.
    ///
    /// The shown frame stays in view until it is dropped.
    pub fn push(&mut self, frame: Frame) {
        if self.frames.len() == self.capacity.get() {
            self.frames.pop_front();
            self.shown = self.shown.saturating_sub(1);
        }
        self.resets += u64::from(frame.after_reset);
        self.frames.push_back((self.resets, frame));
        self.forget_across_reset();
    }

    /// Shows the frame at `index`, oldest first. `false` if there is none.
    pub fn seek(&mut self, index: usize) -> bool {
        let found = index < self.frames.len();
        if found {
            self.shown = index;
            self.forget_across_reset();
        }
        found
    }

    /// The retained frames, oldest first.
    pub fn frames(&self) -> impl Iterator<Item = &Frame> {
        self.frames.iter().map(|(_, frame)| frame)
    }

    /// The state positions of the retained frames, oldest first, split at resets.
    ///
    /// A frame whose position is not finite is left out and breaks the line.
    pub fn segments(&self) -> Vec<Vec<[f64; 3]>> {
        let mut segments: Vec<Vec<[f64; 3]>> = Vec::new();
        let mut previous = None;
        for (resets, frame) in &self.frames {
            if !frame.position.iter().all(|value| value.is_finite()) {
                previous = None;
                continue;
            }
            match segments.last_mut() {
                Some(segment) if previous == Some(resets) => segment.push(frame.position),
                _ => segments.push(vec![frame.position]),
            }
            previous = Some(resets);
        }
        segments
    }

    /// The shown frame, which is the one `highlights()` reads.
    pub fn shown(&self) -> Option<&Frame> {
        self.frames.get(self.shown).map(|(_, frame)| frame)
    }

    /// The active rows of the shown frame only, each with its color.
    pub fn highlights(&self) -> impl Iterator<Item = (u32, [u8; 3])> + '_ {
        self.shown()
            .into_iter()
            .flat_map(|frame| &frame.active_row_ids)
            .map(|&row_id| (row_id, row_color(row_id)))
    }

    /// Remembers a selection made on the shown frame.
    ///
    /// It is cleared for good once a frame on the other side of a reset is shown.
    pub fn select(&mut self, selection: Selection) {
        let shown = self.frames.get(self.shown);
        self.selected = shown.map(|(resets, _)| (*resets, selection));
    }

    pub fn selection(&self) -> Option<Selection> {
        self.selected.map(|(_, selection)| selection)
    }

    fn forget_across_reset(&mut self) {
        let shown = self.frames.get(self.shown).map(|(resets, _)| *resets);
        self.selected = self.selected.filter(|(resets, _)| Some(*resets) == shown);
    }
}
