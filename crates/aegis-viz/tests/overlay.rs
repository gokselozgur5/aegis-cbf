use std::num::NonZeroUsize;

use aegis_viz::{Frame, Overlay};

fn frame(time: f64, active: &[u32], after_reset: bool) -> Frame {
    Frame {
        time,
        active_row_ids: active.to_vec(),
        after_reset,
    }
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
