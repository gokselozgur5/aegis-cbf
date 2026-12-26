use aegis_linalg::ColVec;

/// Refusal to build or expand a polytope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolytopeError {
    /// An intermediate value left the finite range.
    NonFiniteResult,
    /// A face or the initial tetrahedron has no measurable extent.
    DegenerateFace,
}

/// Triangle wound counter-clockwise when seen from outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Indices into the polytope vertices.
    pub vertices: [usize; 3],
    /// Outward unit normal.
    pub normal: ColVec<3>,
}
