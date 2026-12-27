use std::num::NonZeroUsize;

use aegis_viz::{inspect, ClipError, Frame, HalfSpace, InspectError, Overlay, View};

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

#[test]
fn the_newest_run_wins_when_time_restarts() {
    let mut overlay = Overlay::new(NonZeroUsize::new(4).unwrap());
    for (time, id, after_reset) in [
        (0.1, 1, false),
        (0.2, 2, false),
        (0.3, 3, false),
        (0.0, 50, true),
    ] {
        overlay.push(Frame {
            time,
            active_row_ids: vec![id],
            after_reset,
            position: [0.0; 3],
        });
    }
    let rows = cube(1.0);
    let found = inspect(&overlay, 0.25, VIEW, |_| &rows).unwrap();
    assert_eq!(found.row_ids, [50]);
}

#[test]
fn bounds_cover_only_a_bounded_volume() {
    let overlay = history();
    let rows = cube(1.0);
    let whole = inspect(&overlay, 0.0, VIEW, |_| &rows).unwrap();
    assert_eq!(whole.bounds, Some([[-1.0; 3], [1.0; 3]]));
    let open = inspect(&overlay, 0.0, VIEW, |_| &rows[..1]).unwrap();
    assert_eq!(open.bounds, None);
}

#[test]
fn bounds_are_componentwise_over_all_vertices() {
    let row = |normal, offset| HalfSpace { normal, offset };
    let rows = [
        row([-1.0, 0.0, 0.0], 0.0),
        row([0.0, -1.0, 0.0], 0.0),
        row([0.0, 0.0, -1.0], 0.0),
        row([1.0, 1.0, 1.0], 1.0),
    ];
    let found = inspect(&history(), 0.0, VIEW, |_| &rows).unwrap();
    let corners = found.bounds.expect("the tetrahedron is bounded");
    for (corner, expected) in corners.iter().zip([[0.0; 3], [1.0; 3]]) {
        for (value, want) in corner.iter().zip(expected) {
            assert!((value - want).abs() < 1e-9, "{corners:?}");
        }
    }
}

#[test]
fn rejects_bad_requests() {
    let overlay = history();
    let rows = cube(1.0);
    let flat = [HalfSpace {
        normal: [0.0; 3],
        offset: 1.0,
    }];
    let error = |time, view| inspect(&overlay, time, view, |_| &rows).unwrap_err();
    assert_eq!(error(-1.0, VIEW), InspectError::NoFrame);
    assert_eq!(error(f64::NAN, VIEW), InspectError::NonFinite);
    assert_eq!(error(f64::INFINITY, VIEW), InspectError::NonFinite);
    let mut views = [VIEW; 3];
    views[0].yaw = f64::NAN;
    views[1].pitch = f64::INFINITY;
    views[2].distance = f64::NEG_INFINITY;
    for view in views {
        assert_eq!(error(0.0, view), InspectError::NonFinite);
    }
    let clip = inspect(&overlay, 0.0, VIEW, |_| &flat).unwrap_err();
    assert_eq!(clip, InspectError::Clip(ClipError::ZeroNormal));
}
