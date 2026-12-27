use std::collections::VecDeque;
use std::num::NonZeroUsize;

/// One exported step of a transition sequence.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub time: f64,
    pub active_row_ids: Vec<u32>,
    /// Set on the first frame that follows a reset.
    pub after_reset: bool,
}

/// A bounded history of frames and the one currently shown.
#[derive(Clone, Debug)]
pub struct Overlay {
    capacity: NonZeroUsize,
    frames: VecDeque<Frame>,
    shown: usize,
}

impl Overlay {
    pub fn new(capacity: NonZeroUsize) -> Self {
        Self {
            capacity,
            frames: VecDeque::new(),
            shown: 0,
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
        self.frames.push_back(frame);
    }

    /// Shows the frame at `index`, oldest first. `false` if there is none.
    pub fn seek(&mut self, index: usize) -> bool {
        let found = index < self.frames.len();
        if found {
            self.shown = index;
        }
        found
    }

    /// The retained frames, oldest first.
    pub fn frames(&self) -> impl Iterator<Item = &Frame> {
        self.frames.iter()
    }
}
