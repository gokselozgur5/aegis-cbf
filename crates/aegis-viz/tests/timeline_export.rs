use std::num::NonZeroUsize;

use aegis_viz::{inspect, Frame, HalfSpace, InspectError, Overlay, View};

const VIEW: View = View {
    yaw: 0.5,
    pitch: -0.25,
    distance: 4.0,
};

fn history() -> Overlay {
    let mut overlay = Overlay::new(NonZeroUsize::new(3).unwrap());
    for (time, id) in [(0.0, 10), (0.1, 11), (0.2, 12)] {
        overlay.push(Frame {
            time,
            active_row_ids: vec![id],
            after_reset: false,
            position: [0.0; 3],
        });
    }
    overlay
}

/// The six rows of a cube centred on the origin.
fn cube(half_width: f64) -> Vec<HalfSpace> {
    let row = |i: usize| {
        let mut normal = [0.0; 3];
        normal[i / 2] = [1.0, -1.0][i % 2];
        let offset = half_width;
        HalfSpace { normal, offset }
    };
    (0..6).map(row).collect()
}

#[test]
fn the_requested_time_picks_the_frame_whatever_is_shown() {
    let mut overlay = history();
    let cubes = [cube(1.0), cube(2.0), cube(3.0)];
    let at = |overlay: &Overlay, time| {
        inspect(overlay, time, VIEW, |frame| {
            &cubes[(frame.active_row_ids[0] - 10) as usize]
        })
        .unwrap()
    };
    assert!(overlay.seek(0));
    let first = at(&overlay, 0.15);
    assert_eq!((first.time, first.view), (0.1, VIEW));
    assert_eq!(first.row_ids, [11]);
    assert_eq!(first.bounds, Some([[-2.0; 3], [2.0; 3]]));
    assert!(overlay.seek(2));
    assert_eq!(at(&overlay, 0.15), first);
    assert_eq!(at(&overlay, 0.11), at(&overlay, 0.19));
    assert_eq!(at(&overlay, 0.1), first);
}
