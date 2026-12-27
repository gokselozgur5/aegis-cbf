use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::num::NonZeroUsize;

use aegis_viz::{clip_halfspaces, Frame, HalfSpace, Overlay};

#[derive(Clone, Copy)]
struct Step {
    time: f64,
    position: [f64; 3],
    active: &'static [u32],
    after_reset: bool,
    rows: &'static [HalfSpace],
}

const fn row(normal: [f64; 3]) -> HalfSpace {
    HalfSpace {
        normal,
        offset: 1.0,
    }
}

/// A cube of half width 1, then the row with normal (1, 1, 0) that cuts one edge.
const CUT: [HalfSpace; 7] = [
    row([1.0, 0.0, 0.0]),
    row([-1.0, 0.0, 0.0]),
    row([0.0, 1.0, 0.0]),
    row([0.0, -1.0, 0.0]),
    row([0.0, 0.0, 1.0]),
    row([0.0, 0.0, -1.0]),
    row([1.0, 1.0, 0.0]),
];
const CUBE: &[HalfSpace] = CUT.split_at(6).0;

#[rustfmt::skip]
const TRACE: [Step; 5] = [
    Step { time: 0.0, position: [0.0, 0.0, 0.0], active: &[20], after_reset: false, rows: CUBE },
    Step { time: 0.1, position: [0.25, 0.0, 0.0], active: &[20, 30], after_reset: false, rows: &CUT },
    Step { time: 0.2, position: [0.5, 0.25, 0.0], active: &[22, 30], after_reset: false, rows: &CUT },
    Step { time: 0.3, position: [-0.5, 0.0, 0.0], active: &[21], after_reset: true, rows: CUBE },
    Step { time: 0.4, position: [-0.25, 0.0, 0.5], active: &[23, 24], after_reset: false, rows: CUBE },
];

#[test]
fn each_step_of_the_trace_has_the_expected_face_count() {
    let counts = TRACE.map(|step| clip_halfspaces(step.rows).unwrap().faces.len());
    assert_eq!(counts, [6, 7, 7, 6, 6]);
}

fn frame_of(step: &Step) -> Frame {
    Frame {
        time: step.time,
        active_row_ids: step.active.to_vec(),
        after_reset: step.after_reset,
        position: step.position,
    }
}

fn replay(trace: &[Step]) -> Overlay {
    let mut overlay = Overlay::new(NonZeroUsize::new(trace.len()).unwrap());
    for step in trace {
        overlay.push(frame_of(step));
    }
    overlay
}

#[test]
fn seeking_shows_the_rows_and_position_of_that_step_only() {
    let mut overlay = replay(&TRACE);
    let split = [
        TRACE[..3].iter().map(|step| step.position).collect(),
        TRACE[3..]
            .iter()
            .map(|step| step.position)
            .collect::<Vec<_>>(),
    ];
    for index in [0, 4, 3, 2, 1, 0, 3, 1, 4, 0] {
        assert!(overlay.seek(index));
        let (step, shown) = (&TRACE[index], overlay.shown().unwrap());
        assert_eq!(shown.time, step.time, "step {index}");
        assert_eq!(shown.position, step.position, "step {index}");
        assert_eq!(shown.active_row_ids, step.active, "step {index}");
        let ids: Vec<_> = overlay.highlights().map(|(id, _)| id).collect();
        assert_eq!(ids, step.active, "step {index}");
        assert_eq!(overlay.segments(), split, "step {index}");
    }
}

fn digest(trace: &[Step]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for step in trace {
        step.time.to_bits().hash(&mut hasher);
        step.position.map(f64::to_bits).hash(&mut hasher);
        step.active.hash(&mut hasher);
        step.after_reset.hash(&mut hasher);
        for row in step.rows {
            row.normal.map(f64::to_bits).hash(&mut hasher);
            row.offset.to_bits().hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn frame_digest<'a>(frames: impl Iterator<Item = &'a Frame>) -> u64 {
    let mut hasher = DefaultHasher::new();
    for frame in frames {
        frame.time.to_bits().hash(&mut hasher);
        frame.position.map(f64::to_bits).hash(&mut hasher);
        frame.active_row_ids.hash(&mut hasher);
        frame.after_reset.hash(&mut hasher);
    }
    hasher.finish()
}

#[test]
fn playback_leaves_the_trace_unchanged() {
    let before = digest(&TRACE);
    let pushed: Vec<Frame> = TRACE.iter().map(frame_of).collect();
    let expected = frame_digest(pushed.iter());
    let mut overlay = replay(&TRACE);
    for (index, step) in TRACE.iter().enumerate().rev() {
        assert!(overlay.seek(index));
        clip_halfspaces(step.rows).unwrap();
    }
    assert_eq!(digest(&TRACE), before);
    assert_eq!(frame_digest(overlay.frames()), expected);

    let mut changed = TRACE;
    changed[2].position[1] = f64::from_bits(changed[2].position[1].to_bits() ^ 1);
    assert_ne!(digest(&changed), before);
}
