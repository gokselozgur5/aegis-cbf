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
