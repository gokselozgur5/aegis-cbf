/// Failure to evaluate a bounded support mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportError {
    /// A shape field or search direction is NaN or infinite.
    NonFiniteInput,
    /// The shape has no vertices or a negative extent.
    EmptyShape,
    /// The search direction is the zero vector.
    ZeroDirection,
    /// The live vertex count exceeds the fixed hull capacity.
    CapacityExceeded,
    /// An intermediate or support coordinate left the finite range.
    NonFiniteResult,
}
