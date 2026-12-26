use crate::support::{dot, finite_vec, positive_sqrt};
use aegis_linalg::{ColVec, Mat};

/// Smallest sine of a face corner, or relative height, told apart from zero.
const FLATNESS: f64 = 1e-12;

/// Refusal to build or expand a polytope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolytopeError {
    /// A vertex is NaN or infinite.
    NonFiniteInput,
    /// The vertex slots are full.
    VertexCapacity,
    /// The face slots cannot hold the result.
    FaceCapacity,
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

/// Height of `point` over the plane of `face`, zero within rounding.
fn height(face: &Face, on_face: &ColVec<3>, point: &ColVec<3>) -> Result<f64, PolytopeError> {
    let offset = sub(point, on_face);
    let height = dot(&face.normal, &offset).map_err(|_| PolytopeError::NonFiniteResult)?;
    let rounding = FLATNESS * length(&offset)?;
    Ok(if height.abs() > rounding { height } else { 0.0 })
}

/// Closed triangle mesh around a convex volume, with fixed capacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polytope<const V: usize, const F: usize> {
    vertices: [ColVec<3>; V],
    vertex_count: usize,
    faces: [Face; F],
    face_count: usize,
}

const NO_FACE: Face = Face {
    vertices: [0; 3],
    normal: Mat { data: [[0.0]; 3] },
};

impl<const V: usize, const F: usize> Polytope<V, F> {
    /// Builds the tetrahedron over four points given in any order.
    pub fn from_tetrahedron(points: [ColVec<3>; 4]) -> Result<Self, PolytopeError> {
        if !points.iter().all(finite_vec) {
            return Err(PolytopeError::NonFiniteInput);
        }
        let mut body = Self {
            vertices: [Mat { data: [[0.0]; 3] }; V],
            vertex_count: 4,
            faces: [NO_FACE; F],
            face_count: 4,
        };
        let slots = body.vertices.get_mut(..4);
        slots
            .ok_or(PolytopeError::VertexCapacity)?
            .copy_from_slice(&points);
        let slots = body.faces.get_mut(..4);
        let slots = slots.ok_or(PolytopeError::FaceCapacity)?;
        let [p, q, r, s] = points;
        let corners = [
            ([0, 1, 2], p, q, r, s),
            ([0, 1, 3], p, q, s, r),
            ([0, 2, 3], p, r, s, q),
            ([1, 2, 3], q, r, s, p),
        ];
        for (slot, ([i, j, k], a, b, c, opposite)) in slots.iter_mut().zip(corners) {
            let face = Face::through(&a, &b, &c, [i, j, k])?;
            let side = height(&face, &a, &opposite)?;
            if side == 0.0 {
                return Err(PolytopeError::DegenerateFace);
            }
            *slot = if side < 0.0 {
                face
            } else {
                Face::through(&a, &c, &b, [i, k, j])?
            };
        }
        Ok(body)
    }

    /// Vertices in insertion order. Buried vertices keep their index.
    pub fn vertices(&self) -> &[ColVec<3>] {
        self.vertices.get(..self.vertex_count).unwrap_or(&[])
    }

    /// Faces of the closed surface.
    pub fn faces(&self) -> &[Face] {
        self.faces.get(..self.face_count).unwrap_or(&[])
    }
}
