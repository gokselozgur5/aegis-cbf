use std::num::NonZeroUsize;

use aegis_viz::{clip_halfspaces, Frame, HalfSpace, Overlay, Selection};

fn frame(time: f64, active: &[u32], after_reset: bool) -> Frame {
    Frame {
        time,
        active_row_ids: active.to_vec(),
        after_reset,
        position: [0.0; 3],
    }
}

fn frame_at(x: f64, after_reset: bool) -> Frame {
    Frame {
        position: [x, 0.0, 0.0],
        ..frame(0.0, &[], after_reset)
    }
}

fn history(capacity: usize, frames: &[(f64, bool)]) -> Overlay {
    let mut overlay = Overlay::new(NonZeroUsize::new(capacity).unwrap());
    for &(x, after_reset) in frames {
        overlay.push(frame_at(x, after_reset));
    }
    overlay
}

fn exported() -> [Frame; 3] {
    [
        frame(0.0, &[20], false),
        frame(0.1, &[30], false),
        frame(0.2, &[20, 30], true),
    ]
}

fn ids(overlay: &Overlay) -> Vec<u32> {
    overlay.highlights().map(|(row_id, _)| row_id).collect()
}

#[test]
fn highlights_follow_the_shown_frame_and_history_is_bounded() {
    let [first, second, third] = exported();
    let mut overlay = Overlay::new(NonZeroUsize::new(2).unwrap());
    overlay.push(first);
    let color_of_20 = overlay.highlights().next().unwrap().1;
    overlay.push(second.clone());
    assert!(overlay.seek(1));
    assert_eq!(ids(&overlay), [30]);
    overlay.push(third.clone());
    assert!(overlay.seek(1));
    assert_eq!(ids(&overlay), [20, 30]);
    let colors: Vec<_> = overlay.highlights().map(|(_, color)| color).collect();
    assert_eq!(colors[0], color_of_20);
    assert_ne!(colors[0], colors[1]);
    assert!(overlay.frames().eq([&second, &third]));
    assert!(!overlay.seek(2));
}

/// Selects row 20 on a face of a unit cube whose rows are 20 to 25.
fn row_20() -> Selection {
    let rows: Vec<_> = (0..6)
        .map(|row| {
            let sign = if row % 2 == 0 { 1.0 } else { -1.0 };
            let mut normal = [0.0; 3];
            normal[row / 2] = sign;
            let offset = f64::max(sign, 0.0);
            HalfSpace { normal, offset }
        })
        .collect();
    let volume = clip_halfspaces(&rows).unwrap();
    let ids = [20, 21, 22, 23, 24, 25];
    let position = volume
        .faces
        .iter()
        .position(|face| face.halfspace_index == 0);
    Selection::select(&volume, &ids, position.unwrap()).unwrap()
}

#[test]
fn selection_does_not_survive_a_seek_across_a_reset() {
    let [first, second, third] = exported();
    let mut overlay = Overlay::new(NonZeroUsize::new(2).unwrap());
    overlay.push(first);
    overlay.select(row_20());
    overlay.push(second);
    assert_eq!(overlay.selection(), Some(row_20()));
    overlay.push(third);
    assert_eq!(overlay.selection(), Some(row_20()));
    assert!(overlay.seek(1));
    assert_eq!(ids(&overlay), [20, 30]);
    assert_eq!(overlay.selection(), None);
    assert!(overlay.seek(0));
    assert_eq!(overlay.selection(), None);
}

#[test]
fn selection_is_dropped_when_eviction_moves_the_view_past_a_reset() {
    let [first, _, third] = exported();
    let mut overlay = Overlay::new(NonZeroUsize::new(1).unwrap());
    overlay.push(first);
    overlay.select(row_20());
    overlay.push(third);
    assert_eq!(overlay.selection(), None);
}

#[test]
fn trajectory_is_split_at_a_reset() {
    let overlay = history(2, &[(0.0, false), (1.0, false), (5.0, true)]);
    let expected = [vec![[1.0, 0.0, 0.0]], vec![[5.0, 0.0, 0.0]]];
    assert_eq!(overlay.segments(), expected);
}

#[test]
fn trajectory_without_a_reset_is_one_segment() {
    let overlay = history(3, &[(0.0, false), (1.0, false), (5.0, false)]);
    let expected = [vec![[0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, 0.0]]];
    assert_eq!(overlay.segments(), expected);
}

#[test]
fn a_retained_reset_frame_does_not_start_a_second_segment() {
    let overlay = history(2, &[(0.0, false), (1.0, true), (5.0, false)]);
    let expected = [vec![[1.0, 0.0, 0.0], [5.0, 0.0, 0.0]]];
    assert_eq!(overlay.segments(), expected);
}

#[test]
fn empty_history_has_no_segments() {
    assert!(history(2, &[]).segments().is_empty());
}

#[test]
fn a_frame_without_a_finite_position_breaks_the_trajectory() {
    let overlay = history(3, &[(0.0, false), (f64::NAN, false), (2.0, false)]);
    let expected = [vec![[0.0; 3]], vec![[2.0, 0.0, 0.0]]];
    assert_eq!(overlay.segments(), expected);

    let overlay = history(2, &[(f64::INFINITY, false), (1.0, false)]);
    assert_eq!(overlay.segments(), [vec![[1.0, 0.0, 0.0]]]);

    assert!(history(2, &[(f64::NAN, false)]).segments().is_empty());
}

#[test]
fn the_shown_frame_follows_the_history_when_the_oldest_is_dropped() {
    let [first, second, third] = exported();
    let mut overlay = Overlay::new(NonZeroUsize::new(2).unwrap());
    assert_eq!(overlay.shown(), None);
    overlay.push(first);
    overlay.push(second.clone());
    assert!(overlay.seek(1));
    overlay.push(third.clone());
    assert_eq!(overlay.shown(), Some(&second));
    overlay.push(frame(0.3, &[], false));
    assert_eq!(overlay.shown(), Some(&third));
}

/// Number of different colors in one frame with these active rows.
fn color_count(active: &[u32]) -> usize {
    let mut overlay = Overlay::new(NonZeroUsize::new(1).unwrap());
    overlay.push(frame(0.0, active, false));
    let mut colors: Vec<_> = overlay.highlights().map(|(_, color)| color).collect();
    colors.sort_unstable();
    colors.dedup();
    colors.len()
}

#[test]
fn rows_less_than_1530_apart_get_different_colors() {
    assert_eq!(color_count(&[0, 610]), 2);
    let low: Vec<u32> = (0..1530).collect();
    assert_eq!(color_count(&low), 1530);
    // The product with the multiplier leaves u32 inside this run.
    let high: Vec<u32> = (51_745_830..51_745_830 + 1530).collect();
    assert_eq!(color_count(&high), 1530);
}

#[test]
fn a_later_shown_frame_stays_in_view_when_the_oldest_is_dropped() {
    let [first, second, third] = exported();
    let mut overlay = Overlay::new(NonZeroUsize::new(3).unwrap());
    overlay.push(first);
    overlay.push(second);
    overlay.push(third.clone());
    assert!(overlay.seek(2));
    assert_eq!(overlay.shown(), Some(&third));
    overlay.push(frame(0.3, &[], false));
    assert_eq!(overlay.shown(), Some(&third));
}

#[test]
fn a_position_not_finite_on_y_or_z_breaks_the_trajectory() {
    let expected = [vec![[0.0; 3]], vec![[2.0, 0.0, 0.0]]];
    for position in [[1.0, f64::NAN, 0.0], [1.0, 0.0, f64::NEG_INFINITY]] {
        let mut overlay = history(3, &[(0.0, false)]);
        overlay.push(Frame {
            position,
            ..frame_at(1.0, false)
        });
        overlay.push(frame_at(2.0, false));
        assert_eq!(overlay.segments(), expected);
    }
}
