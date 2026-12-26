use crate::support::{dot, positive_sqrt};
use aegis_linalg::{ColVec, Mat};

/// Smallest sine of a face corner, or relative height, told apart from zero.
const FLATNESS: f64 = 1e-12;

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

fn sub(left: &ColVec<3>, right: &ColVec<3>) -> ColVec<3> {
    let mut result = *left;
    for ([value], [other]) in result.data.iter_mut().zip(&right.data) {
        *value -= other;
    }
    result
}

fn length(vector: &ColVec<3>) -> Result<f64, PolytopeError> {
    let squared = dot(vector, vector).map_err(|_| PolytopeError::NonFiniteResult)?;
    Ok(if squared > 0.0 {
        positive_sqrt(squared)
    } else {
        0.0
    })
}

impl Face {
    /// Builds the face through `a`, `b` and `c`, listed counter-clockwise.
    pub fn through(
        a: &ColVec<3>,
        b: &ColVec<3>,
        c: &ColVec<3>,
        vertices: [usize; 3],
    ) -> Result<Self, PolytopeError> {
        let (u, v) = (sub(b, a), sub(c, a));
        let ([[ux], [uy], [uz]], [[vx], [vy], [vz]]) = (u.data, v.data);
        let cross = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
        let normal = Mat {
            data: cross.map(|value| [value]),
        };
        let size = length(&normal)?;
        if size <= FLATNESS * length(&u)? * length(&v)? {
            return Err(PolytopeError::DegenerateFace);
        }
        Ok(Self {
            vertices,
            normal: Mat {
                data: cross.map(|value| [value / size]),
            },
        })
    }
}

/// Closed triangle mesh around a convex volume, with fixed capacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polytope<const V: usize, const F: usize> {
    vertices: [ColVec<3>; V],
    vertex_count: usize,
    faces: [Face; F],
    face_count: usize,
}

impl<const V: usize, const F: usize> Polytope<V, F> {
    /// Vertices in insertion order. Buried vertices keep their index.
    pub fn vertices(&self) -> &[ColVec<3>] {
        self.vertices.get(..self.vertex_count).unwrap_or(&[])
    }

    /// Faces of the closed surface.
    pub fn faces(&self) -> &[Face] {
        self.faces.get(..self.face_count).unwrap_or(&[])
    }
}
