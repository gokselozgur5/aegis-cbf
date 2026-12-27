use crate::{clip_halfspaces, ClipError, ClippedVolume, Frame, HalfSpace, Overlay, VolumeKind};

/// The view parameters of an inspection, recorded as given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
}

/// The visible geometry of one replay time.
#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    /// The time of the chosen frame, not the requested one.
    pub time: f64,
    pub view: View,
    pub row_ids: Vec<u32>,
    pub volume: ClippedVolume,
    /// Minimum and maximum corner, for a bounded volume only.
    pub bounds: Option<[[f64; 3]; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectError {
    /// The time or a view component is not finite.
    NonFinite,
    /// No retained frame is at or before the requested time.
    NoFrame,
    Clip(ClipError),
}

fn bounds(volume: &ClippedVolume) -> Option<[[f64; 3]; 2]> {
    if volume.kind != VolumeKind::Bounded {
        return None;
    }
    let first = *volume.vertices.first()?;
    let grow = |[low, high]: [[f64; 3]; 2], vertex: &[f64; 3]| {
        [
            std::array::from_fn(|axis| low[axis].min(vertex[axis])),
            std::array::from_fn(|axis| high[axis].max(vertex[axis])),
        ]
    };
    Some(volume.vertices.iter().fold([first; 2], grow))
}

/// Describes the last retained frame at or before `time`.
///
/// The result does not depend on the shown frame or on earlier seeks.
///
/// "Last" means last in history order, and `time` only filters the frames.
/// When replay time restarts after a reset, the newest run therefore wins, and
/// a frame of an earlier run can be out of reach at every requested time.
pub fn inspect<'a>(
    overlay: &Overlay,
    time: f64,
    view: View,
    rows: impl FnOnce(&Frame) -> &'a [HalfSpace],
) -> Result<Inspection, InspectError> {
    let values = [time, view.yaw, view.pitch, view.distance];
    if !values.iter().all(|value| value.is_finite()) {
        return Err(InspectError::NonFinite);
    }
    let reached = overlay.frames().filter(|frame| frame.time <= time);
    let frame = reached.last().ok_or(InspectError::NoFrame)?;
    let volume = clip_halfspaces(rows(frame)).map_err(InspectError::Clip)?;
    Ok(Inspection {
        time: frame.time,
        view,
        row_ids: frame.active_row_ids.clone(),
        bounds: bounds(&volume),
        volume,
    })
}
