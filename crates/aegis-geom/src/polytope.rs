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
    /// The result would not be closed and convex within rounding.
    InconsistentSurface,
    /// The new point does not extend the polytope.
    PointNotOutside,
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

/// Euclidean length, rescaled when the squared length would underflow.
fn length(vector: &ColVec<3>) -> Result<f64, PolytopeError> {
    let squared = dot(vector, vector).map_err(|_| PolytopeError::NonFiniteResult)?;
    if squared >= f64::MIN_POSITIVE {
        return Ok(positive_sqrt(squared));
    }
    let values = vector.data.iter();
    let largest = values.fold(0.0, |most: f64, [value]| most.max(value.abs()));
    if largest == 0.0 {
        return Ok(0.0);
    }
    let scaled = Mat {
        data: vector.data.map(|[value]| [value / largest]),
    };
    let squared = dot(&scaled, &scaled).map_err(|_| PolytopeError::NonFiniteResult)?;
    Ok(largest * positive_sqrt(squared))
}

/// Power of two that lifts `u` and `v` when no component reaches 1, else 1.
///
/// Multiplying by it is exact and keeps tiny edges clear of underflow.
fn lift(u: &ColVec<3>, v: &ColVec<3>) -> f64 {
    let values = u.data.iter().chain(&v.data);
    let largest = values.fold(0.0, |most: f64, [value]| most.max(value.abs()));
    if largest < 1.0 {
        // Biased exponent `e` maps to `2046 - e`; a subnormal gets `2^1023`.
        f64::from_bits((2046 - (largest.to_bits() >> 52)) << 52)
    } else {
        1.0
    }
}

fn scale(vector: ColVec<3>, factor: f64) -> ColVec<3> {
    Mat {
        data: vector.data.map(|[value]| [value * factor]),
    }
}

impl Face {
    /// Builds the face through `a`, `b` and `c`, listed counter-clockwise.
    ///
    /// A triangle whose smallest corner sine is at most `1e-12` is refused as
    /// `DegenerateFace`, whichever corner is listed first, up to rounding at
    /// the limit itself.
    ///
    /// Edges whose components are all below 1 are first rescaled by one power
    /// of two, so a small size alone is no reason for refusal. A cross product
    /// whose squared length is still below `f64::MIN_POSITIVE` keeps too few
    /// bits to be scaled to unit length and is refused as `DegenerateFace`.
    pub fn through(
        a: &ColVec<3>,
        b: &ColVec<3>,
        c: &ColVec<3>,
        vertices: [usize; 3],
    ) -> Result<Self, PolytopeError> {
        // Edges from the corner opposite the longest edge keep the normal
        // accurate for a needle, whichever corner is listed first.
        let (ab, bc, ca) = (sub(b, a), sub(c, b), sub(a, c));
        let (ab, bc, ca) = (length(&ab)?, length(&bc)?, length(&ca)?);
        let (a, b, c) = if bc >= ab && bc >= ca {
            (a, b, c)
        } else if ca >= ab {
            (b, c, a)
        } else {
            (c, a, b)
        };
        let (u, v) = (sub(b, a), sub(c, a));
        let factor = lift(&u, &v);
        let (u, v, w) = (scale(u, factor), scale(v, factor), scale(sub(c, b), factor));
        let ([[ux], [uy], [uz]], [[vx], [vy], [vz]]) = (u.data, v.data);
        let cross = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
        let normal = Mat {
            data: cross.map(|value| [value]),
        };
        let squared = dot(&normal, &normal).map_err(|_| PolytopeError::NonFiniteResult)?;
        if squared < f64::MIN_POSITIVE {
            return Err(PolytopeError::DegenerateFace);
        }
        let size = positive_sqrt(squared);
        // Over the two longest edges, `size` is the smallest corner sine.
        let mut edges = [length(&u)?, length(&v)?, length(&w)?];
        edges.sort_unstable_by(f64::total_cmp);
        let [_, middle, longest] = edges;
        if size <= FLATNESS * middle * longest {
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

/// Orders directed `edges` into one closed cycle, keeping the first in place.
///
/// Fewer than three edges, a vertex left twice, an open chain or more than one
/// loop is `InconsistentSurface`; the slice may then be partly reordered.
pub fn order_horizon(edges: &mut [(usize, usize)]) -> Result<(), PolytopeError> {
    let broken = PolytopeError::InconsistentSurface;
    let mut starts = edges.iter().enumerate();
    let forks = starts.any(|(i, a)| edges.iter().skip(i + 1).any(|b| a.0 == b.0));
    if edges.len() < 3 || forks {
        return Err(broken);
    }
    for next in 1..edges.len() {
        let end = edges.get(next - 1).ok_or(broken)?.1;
        let mut rest = edges.iter().skip(next);
        let found = rest.position(|edge| edge.0 == end).ok_or(broken)?;
        edges.swap(next, next + found);
    }
    match (edges.first(), edges.last()) {
        (Some(first), Some(last)) if last.1 == first.0 => Ok(()),
        _ => Err(broken),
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
            // The nearest corner makes the verdict independent of the input order.
            let mut nearest = a;
            for corner in [b, c] {
                if length(&sub(&opposite, &corner))? < length(&sub(&opposite, &nearest))? {
                    nearest = corner;
                }
            }
            let side = height(&face, &nearest, &opposite)?;
            if side == 0.0 {
                return Err(PolytopeError::DegenerateFace);
            }
            *slot = if side < 0.0 {
                face
            } else {
                Face::through(&a, &c, &b, [i, k, j])?
            };
        }
        body.certify()?;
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
    /// Adds `point`, replacing the faces it sees. A refusal changes nothing.
    ///
    /// In exact arithmetic, a vertex of an accepted polytope lies above a face
    /// plane by at most `(2 * sqrt(3) * 1e-12 + 32 * f64::EPSILON / s) * M`,
    /// where `s` is the smallest corner sine of that face and `M` is the largest
    /// absolute vertex coordinate. The first term is the height counted as zero,
    /// the second the error of the stored normal.
    pub fn expand(&mut self, point: ColVec<3>) -> Result<(), PolytopeError> {
        if !finite_vec(&point) {
            return Err(PolytopeError::NonFiniteInput);
        }
        let mut next = *self;
        let new = next.vertex_count;
        let slot = next.vertices.get_mut(new);
        *slot.ok_or(PolytopeError::VertexCapacity)? = point;
        next.vertex_count += 1;
        let mut seen = [false; F];
        next.face_count = 0;
        for (face, seen) in self.faces().iter().zip(&mut seen) {
            *seen = height(face, self.corner(face.vertices[0])?, &point)? > 0.0;
            if !*seen {
                next.push(*face)?;
            }
        }
        if next.face_count == self.face_count {
            return Err(PolytopeError::PointNotOutside);
        }
        let visible = || {
            let faces = self.faces().iter().zip(&seen);
            faces.filter(|(_, &seen)| seen).flat_map(|(face, _)| {
                let [a, b, c] = face.vertices;
                [(a, b), (b, c), (c, a)]
            })
        };
        // A visible edge without a visible reverse lies on the horizon.
        let mut horizon = [(0, 0); F];
        let mut length = 0;
        for (a, b) in visible().filter(|&(a, b)| !visible().any(|edge| edge == (b, a))) {
            let slot = horizon.get_mut(length);
            *slot.ok_or(PolytopeError::FaceCapacity)? = (a, b);
            length += 1;
        }
        let horizon = horizon.get_mut(..length);
        let horizon = horizon.ok_or(PolytopeError::FaceCapacity)?;
        order_horizon(horizon)?;
        for &mut (a, b) in horizon {
            let face = Face::through(self.corner(a)?, self.corner(b)?, &point, [a, b, new])?;
            next.push(face)?;
        }
        next.certify()?;
        *self = next;
        Ok(())
    }

    /// Accepts only a closed surface whose face planes bound every vertex.
    ///
    /// A computed normal can be off by about `eps / sine`, too much for a thin
    /// face. A height is one dot product with error near `eps * |offset|`, far
    /// below `FLATNESS * |offset|`, so testing the stored normals is reliable.
    fn certify(&self) -> Result<(), PolytopeError> {
        let edges = || {
            self.faces().iter().flat_map(|face| {
                let [a, b, c] = face.vertices;
                [(a, b), (b, c), (c, a)]
            })
        };
        let count = |wanted| edges().filter(|&edge| edge == wanted).count();
        if !edges().all(|(a, b)| count((a, b)) == 1 && count((b, a)) == 1) {
            return Err(PolytopeError::InconsistentSurface);
        }
        for face in self.faces() {
            let base = self.corner(face.vertices[0])?;
            for (index, vertex) in self.vertices().iter().enumerate() {
                let height = height(face, base, vertex)?;
                if height > 0.0 || (height < 0.0 && face.vertices.contains(&index)) {
                    return Err(PolytopeError::InconsistentSurface);
                }
            }
        }
        Ok(())
    }

    fn corner(&self, index: usize) -> Result<&ColVec<3>, PolytopeError> {
        // Faces only hold stored indices, so this refusal is unreachable.
        self.vertices()
            .get(index)
            .ok_or(PolytopeError::VertexCapacity)
    }

    fn push(&mut self, face: Face) -> Result<(), PolytopeError> {
        let slot = self.faces.get_mut(self.face_count);
        *slot.ok_or(PolytopeError::FaceCapacity)? = face;
        self.face_count += 1;
        Ok(())
    }
}
