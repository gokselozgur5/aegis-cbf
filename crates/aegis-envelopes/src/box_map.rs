//! Maps actuator box rows back to the original axis and bound side.

/// Inclusive actuator bound selected by a row or an active component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundSide {
    /// The lower limit of the axis.
    Lower,
    /// The upper limit of the axis.
    Upper,
}

/// Original actuator axis and bound side for one inequality row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowBound {
    /// Axis index in the original actuator coordinates.
    pub axis: usize,
    /// Bound direction encoded by the row.
    pub side: BoundSide,
}

/// Active bound of one actuator component, identified independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveBound {
    /// The command lies strictly inside both limits.
    Interior,
    /// The command sits on or beyond the lower limit only.
    Lower,
    /// The command sits on or beyond the upper limit only.
    Upper,
    /// Both limits are active because the axis is fixed.
    Fixed,
}
