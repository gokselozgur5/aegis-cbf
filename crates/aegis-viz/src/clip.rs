pub const MAX_HALFSPACES: usize = 32;

const MAX_VERTICES: usize = 256;
const MERGE_TOL: f64 = 1.0e-12;
const MAX_MERGE: f64 = 1.0e-9;
const FEAS_TOL: f64 = 1.0e-9;
const RANK_TOL: f64 = 1.0e-12;
const PLANE_TOL: f64 = 1.0e-9;
const PIVOT_TOL: f64 = 1.0e-14;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HalfSpace {
    pub normal: [f64; 3],
    pub offset: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeKind {
    Bounded,
    Empty,
    Degenerate,
    Unbounded,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub halfspace_index: usize,
    pub vertex_indices: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClippedVolume {
    pub kind: VolumeKind,
    pub vertices: Vec<[f64; 3]>,
    pub faces: Vec<Face>,
    pub halfspaces: Vec<HalfSpace>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipError {
    NonFiniteInput,
    ZeroNormal,
    CapacityExceeded,
}

fn row_is_nonfinite(row: &HalfSpace) -> bool {
    !row.offset.is_finite() || row.normal.iter().any(|value| !value.is_finite())
}

fn row_is_zero_normal(row: &HalfSpace) -> bool {
    row.normal[0] == 0.0 && row.normal[1] == 0.0 && row.normal[2] == 0.0
}

// Dividing by a power of two keeps the row exact. It is the smallest one that is
// not below the largest component, read from the exponent bits.
fn unit_row(row: &HalfSpace) -> HalfSpace {
    let largest = row.normal.iter().fold(0.0_f64, |max, v| max.max(v.abs()));
    let bits = largest.to_bits();
    let inexact = bits & ((1 << 52) - 1) != 0;
    let exponent = (bits >> 52) as i64 - 1023 + i64::from(inexact);
    if (-999..=1000).contains(&exponent) {
        let scale = f64::from_bits(((exponent + 1023) as u64) << 52);
        return HalfSpace {
            normal: row.normal.map(|value| value / scale),
            offset: (row.offset / scale).clamp(-f64::MAX, f64::MAX),
        };
    }
    // Near the ends of the range, divide by the length, largest component
    // first so that the squares stay finite.
    let scaled = row.normal.map(|value| value / largest);
    let length = norm(scaled);
    HalfSpace {
        normal: scaled.map(|value| value / length),
        offset: ((row.offset / largest) / length).clamp(-f64::MAX, f64::MAX),
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn canon_zero(value: f64) -> f64 {
    if value == 0.0 {
        0.0
    } else {
        value
    }
}

fn canon_point(point: [f64; 3]) -> [f64; 3] {
    [
        canon_zero(point[0]),
        canon_zero(point[1]),
        canon_zero(point[2]),
    ]
}

fn solve3(rows: [HalfSpace; 3]) -> Option<[f64; 3]> {
    let mut matrix = [[0.0; 4]; 3];
    for (index, row) in rows.iter().enumerate() {
        matrix[index][0] = row.normal[0];
        matrix[index][1] = row.normal[1];
        matrix[index][2] = row.normal[2];
        matrix[index][3] = row.offset;
    }
    for col in 0..3 {
        let mut pivot = col;
        for candidate in (col + 1)..3 {
            if matrix[candidate][col].abs() > matrix[pivot][col].abs() {
                pivot = candidate;
            }
        }
        if matrix[pivot][col] == 0.0 {
            return None;
        }
        matrix.swap(col, pivot);
        let diag = matrix[col][col];
        for entry in matrix[col].iter_mut().skip(col) {
            *entry /= diag;
        }
        let pivot_row = matrix[col];
        for (row_index, row) in matrix.iter_mut().enumerate() {
            if row_index == col {
                continue;
            }
            let factor = row[col];
            for (entry, pivot_entry) in row.iter_mut().zip(pivot_row.iter()).skip(col) {
                *entry -= factor * pivot_entry;
            }
        }
    }
    Some(canon_point([matrix[0][3], matrix[1][3], matrix[2][3]]))
}

// a * b - c * d without the cancellation error of two rounded products.
fn diff_of_products(a: f64, b: f64, c: f64, d: f64) -> f64 {
    let cd = c * d;
    let error = (-c).mul_add(d, cd);
    a.mul_add(b, -cd) + error
}

fn exact_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        diff_of_products(a[1], b[2], a[2], b[1]),
        diff_of_products(a[2], b[0], a[0], b[2]),
        diff_of_products(a[0], b[1], a[1], b[0]),
    ]
}

// The normals are dependent when rounding their components can make the
// determinant zero. Nearly parallel normals have small cofactors, so a small
// determinant alone does not make them dependent.
fn is_dependent(rows: &[HalfSpace; 3]) -> bool {
    let [n0, n1, n2] = rows.map(|row| row.normal);
    let cofactors = [
        exact_cross(n1, n2),
        exact_cross(n2, n0),
        exact_cross(n0, n1),
    ];
    let size: f64 = [n0, n1, n2]
        .iter()
        .zip(&cofactors)
        .map(|(normal, cofactor)| dot(normal.map(f64::abs), cofactor.map(f64::abs)))
        .sum();
    dot(n0, cofactors[0]).abs() <= 8.0 * f64::EPSILON * size
}

// offset - normal . point, keeping what each product and each sum rounds away.
fn residual(row: &HalfSpace, point: [f64; 3]) -> f64 {
    let (mut sum, mut lost) = (row.offset, 0.0);
    for (normal, coordinate) in row.normal.into_iter().zip(point) {
        let product = -normal * coordinate;
        let next = sum + product;
        let added = next - sum;
        lost += (sum - (next - added)) + (product - added);
        lost += (-normal).mul_add(coordinate, -product);
        sum = next;
    }
    sum + lost
}

// Solving again for the leftover offsets removes the error that elimination
// carries from a row with large terms into the other rows.
fn solve_corner(rows: [HalfSpace; 3]) -> Option<[f64; 3]> {
    if is_dependent(&rows) {
        return None;
    }
    let point = solve3(rows)?;
    let mut refined = point;
    for _ in 0..3 {
        let step = solve3(rows.map(|row| HalfSpace {
            normal: row.normal,
            offset: residual(&row, refined),
        }))?;
        refined = canon_point([0, 1, 2].map(|k| refined[k] + step[k]));
    }
    let finite = refined.iter().all(|value| value.is_finite());
    Some(if finite { refined } else { point })
}

// Rounding error grows with the coordinates of a solved point, over all axes.
fn rounding_tol(base: f64, ulps: f64, points: &[[f64; 3]]) -> f64 {
    let size = points
        .iter()
        .flatten()
        .fold(0.0_f64, |max, value| max.max(value.abs()));
    base.max(ulps * f64::EPSILON * size)
}

fn terms(row: &HalfSpace, point: [f64; 3]) -> f64 {
    let products: f64 = (0..3).map(|k| (row.normal[k] * point[k]).abs()).sum();
    products + row.offset.abs()
}

// How far rounding can move each coordinate of the point the solved rows give.
fn error_scale(point: [f64; 3], solved: &[HalfSpace; 3]) -> [f64; 3] {
    let [n0, n1, n2] = solved.map(|row| row.normal);
    let cofactors = [cross(n1, n2), cross(n2, n0), cross(n0, n1)];
    let det = dot(n0, cofactors[0]);
    let sizes = solved.map(|row| terms(&row, point));
    [0, 1, 2].map(|k| {
        (0..3)
            .map(|i| (cofactors[i][k] / det).abs() * sizes[i])
            .sum()
    })
}

// A row's tolerance covers only the rounding error that can reach that row.
fn point_is_feasible(point: [f64; 3], solved: [HalfSpace; 3], halfspaces: &[HalfSpace]) -> bool {
    if !point.iter().all(|value| value.is_finite()) {
        return false;
    }
    let top = rounding_tol(FEAS_TOL, 16.0, &[point]);
    let error = error_scale(point, &solved);
    halfspaces.iter().all(|row| {
        let reach = [0, 1, 2].map(|k| error[k] + point[k].abs());
        let own = dot(row.normal.map(f64::abs), reach) + row.offset.abs();
        let tol = FEAS_TOL.max(top.min(16.0 * f64::EPSILON * own));
        // Corners are refined to the rounding of their own coordinates, so the
        // exact residual is known to a few ulps of the terms at the point. A
        // wider tolerance admits points off nearly parallel planes. The largest
        // coordinate is included because a coordinate that is exactly zero can
        // be solved with a remainder that grows with the other coordinates.
        let largest = point
            .iter()
            .fold(0.0_f64, |max, value| max.max(value.abs()));
        let known = point.map(|value| value.abs() + f64::EPSILON * largest);
        let size = dot(row.normal.map(f64::abs), known) + row.offset.abs();
        let excess = -residual(row, point);
        if excess.is_finite() && size.is_finite() {
            return excess <= tol.min(4.0 * f64::EPSILON * size);
        }
        dot(row.normal, point) - row.offset <= tol
    })
}

type Corner = ([f64; 3], [f64; 3]); // a solved point and its error_scale

fn same_vertex((left, left_error): Corner, (right, right_error): Corner) -> bool {
    // Only corners closer than their rounding error are one vertex.
    // Solving amplifies that error when the planes are nearly dependent,
    // so the merge distance is wider than the residual tolerance.
    let global = rounding_tol(MERGE_TOL, 16.0, &[left, right]);
    (0..3).all(|axis| {
        // A large coordinate on another axis must not widen this one.
        let error = left_error[axis] + right_error[axis];
        let tol = MERGE_TOL
            .max(global.min(16.0 * f64::EPSILON * error))
            .max((4.0 * f64::EPSILON * error).min(MAX_MERGE));
        (left[axis] - right[axis]).abs() <= tol
    })
}

fn push_unique(corners: &mut Vec<Corner>, corner: Corner) -> Result<(), ClipError> {
    if corners.iter().any(|stored| same_vertex(*stored, corner)) {
        return Ok(());
    }
    if corners.len() == MAX_VERTICES {
        return Err(ClipError::CapacityExceeded);
    }
    corners.push(corner);
    Ok(())
}

fn enumerate_vertices(halfspaces: &[HalfSpace]) -> Result<Vec<[f64; 3]>, ClipError> {
    let mut corners = Vec::new();
    let count = halfspaces.len();
    for i in 0..count {
        for j in (i + 1)..count {
            for k in (j + 1)..count {
                let solved = [halfspaces[i], halfspaces[j], halfspaces[k]];
                let Some(point) = solve_corner(solved) else {
                    continue;
                };
                if point_is_feasible(point, solved, halfspaces) {
                    let corner = (point, error_scale(point, &solved));
                    push_unique(&mut corners, corner)?;
                }
            }
        }
    }
    let mut vertices: Vec<[f64; 3]> = corners.into_iter().map(|(point, _)| point).collect();
    vertices.sort_by(|left, right| {
        left[0]
            .total_cmp(&right[0])
            .then(left[1].total_cmp(&right[1]))
            .then(left[2].total_cmp(&right[2]))
    });
    Ok(vertices)
}

fn gram_schmidt(halfspaces: &[HalfSpace]) -> Vec<[f64; 3]> {
    let mut basis: Vec<[f64; 3]> = Vec::new();
    for row in halfspaces {
        let mut vector = row.normal;
        // A second pass removes what rounding leaves along the earlier axes.
        for axis in basis.iter().chain(&basis) {
            let projection = dot(vector, *axis);
            vector[0] -= projection * axis[0];
            vector[1] -= projection * axis[1];
            vector[2] -= projection * axis[2];
        }
        let length = norm(vector);
        let scale = norm(row.normal);
        if length > RANK_TOL * scale {
            basis.push([vector[0] / length, vector[1] / length, vector[2] / length]);
        }
        if basis.len() == 3 {
            break;
        }
    }
    basis
}

fn reduced_feasible_1d(rows: &[([f64; 2], f64)]) -> bool {
    let mut lower = f64::NEG_INFINITY;
    let mut upper = f64::INFINITY;
    for (alpha, offset) in rows {
        let coeff = alpha[0];
        if coeff.abs() <= RANK_TOL {
            if *offset < -FEAS_TOL {
                return false;
            }
            continue;
        }
        let bound = offset / coeff;
        if coeff > 0.0 {
            upper = upper.min(bound);
        } else {
            lower = lower.max(bound);
        }
    }
    lower <= upper + FEAS_TOL
}

fn reduced_feasible_2d(
    rows: &[([f64; 2], f64)],
    halfspaces: &[HalfSpace],
    basis: &[[f64; 3]],
) -> bool {
    let count = rows.len();
    for i in 0..count {
        for j in (i + 1)..count {
            let (a1, b1) = rows[i];
            let (a2, b2) = rows[j];
            let det = a1[0] * a2[1] - a1[1] * a2[0];
            if det.abs() < PIVOT_TOL {
                continue;
            }
            let solve = |b1: f64, b2: f64| {
                (
                    (b1 * a2[1] - a1[1] * b2) / det,
                    (a1[0] * b2 - b1 * a2[0]) / det,
                )
            };
            // A second solve for the leftover offsets keeps the point on its rows.
            let (p0, p1) = solve(b1, b2);
            let (s0, s1) = solve(
                b1 - (a1[0] * p0 + a1[1] * p1),
                b2 - (a2[0] * p0 + a2[1] * p1),
            );
            let (t0, t1) = (p0 + s0, p1 + s1);
            if !(t0.is_finite() && t1.is_finite()) {
                continue;
            }
            let point = [0, 1, 2].map(|k| t0 * basis[0][k] + t1 * basis[1][k]);
            // Rounding error of each row's residual grows with its own terms.
            if rows.iter().zip(halfspaces).all(|((alpha, offset), row)| {
                let size = (alpha[0] * t0).abs() + (alpha[1] * t1).abs() + offset.abs();
                let tol = FEAS_TOL
                    .max(64.0 * f64::EPSILON * size)
                    .max(f64::EPSILON * terms(row, point));
                alpha[0] * t0 + alpha[1] * t1 - offset <= tol
            }) {
                return true;
            }
        }
    }
    false
}

fn has_solvable_triple(halfspaces: &[HalfSpace]) -> bool {
    let count = halfspaces.len();
    (0..count).any(|i| {
        ((i + 1)..count).any(|j| {
            ((j + 1)..count)
                .any(|k| solve_corner([halfspaces[i], halfspaces[j], halfspaces[k]]).is_some())
        })
    })
}

fn is_feasible(halfspaces: &[HalfSpace]) -> Result<bool, ClipError> {
    if halfspaces.is_empty() {
        return Ok(true);
    }
    let mut basis = gram_schmidt(halfspaces);
    if basis.len() == 3 {
        // With a solvable triple, a missing corner means the rows contradict.
        if has_solvable_triple(halfspaces) {
            return Ok(!enumerate_vertices(halfspaces)?.is_empty());
        }
        basis.truncate(2);
    }
    if basis.is_empty() {
        return Ok(halfspaces.iter().all(|row| row.offset >= -FEAS_TOL));
    }
    let mut reduced = Vec::with_capacity(halfspaces.len());
    for row in halfspaces {
        let mut alpha = [0.0; 2];
        for (index, axis) in basis.iter().enumerate() {
            alpha[index] = dot(row.normal, *axis);
        }
        reduced.push((alpha, row.offset));
    }
    if basis.len() == 1 {
        Ok(reduced_feasible_1d(&reduced))
    } else {
        Ok(reduced_feasible_2d(&reduced, halfspaces, &basis))
    }
}

fn recession_nontrivial(halfspaces: &[HalfSpace]) -> bool {
    if gram_schmidt(halfspaces).len() < 3 {
        return true;
    }
    let count = halfspaces.len();
    for i in 0..count {
        for j in (i + 1)..count {
            let direction = cross(halfspaces[i].normal, halfspaces[j].normal);
            if norm(direction) <= PIVOT_TOL {
                continue;
            }
            let backward = direction.map(|value| -value);
            let recedes = |d: [f64; 3]| {
                halfspaces.iter().all(|row| {
                    dot(row.normal, d) <= 0.0 || is_dependent(&[halfspaces[i], halfspaces[j], *row])
                })
            };
            if recedes(direction) || recedes(backward) {
                return true;
            }
        }
    }
    false
}

fn affine_rank(vertices: &[[f64; 3]]) -> usize {
    let Some(origin) = vertices.first() else {
        return 0;
    };
    let furthest = |from: [f64; 3]| {
        [0, 1, 2].map(|k| {
            vertices
                .iter()
                .fold(0.0_f64, |max, v| max.max((v[k] - from[k]).abs()))
        })
    };
    let largest = furthest([0.0; 3]);
    // Every axis is measured in units of its own extent, so the rounding of a
    // long axis cannot hide a short one and no square overflows.
    let extent = furthest(*origin).map(|value| if value > 0.0 { value } else { 1.0 });
    let mut basis: Vec<[f64; 3]> = Vec::new();
    while basis.len() < 3 {
        let mut farthest = [0.0; 3];
        for vertex in vertices {
            let mut vector = [0, 1, 2].map(|k| (vertex[k] - origin[k]) / extent[k]);
            // A second pass removes what rounding leaves along the earlier axes.
            for axis in basis.iter().chain(&basis) {
                let projection = dot(vector, *axis);
                vector = [0, 1, 2].map(|k| vector[k] - projection * axis[k]);
            }
            if norm(vector) > norm(farthest) {
                farthest = vector;
            }
        }
        let length = norm(farthest);
        let axis = farthest.map(|value| value / length);
        // The plane normal and the distance from it, back in the input units.
        // Dividing by the largest component first keeps the squares from underflowing.
        let normal = [0, 1, 2].map(|k| axis[k] / extent[k]);
        let top = normal.iter().fold(0.0_f64, |max, v| max.max(v.abs()));
        let normal = normal.map(|value| value / top);
        let distance = length / top / norm(normal);
        let size = dot(normal.map(f64::abs), largest) / norm(normal);
        if length == 0.0 || distance <= PLANE_TOL.max(128.0 * f64::EPSILON * size) {
            break;
        }
        basis.push(axis);
    }
    basis.len()
}

fn supporting_faces(halfspaces: &[HalfSpace], vertices: &[[f64; 3]]) -> Vec<Face> {
    let mut faces = Vec::new();
    for (halfspace_index, row) in halfspaces.iter().enumerate() {
        let mut vertex_indices = Vec::new();
        for (index, vertex) in vertices.iter().enumerate() {
            let residual = dot(row.normal, *vertex) - row.offset;
            if residual.abs() <= PLANE_TOL.max(64.0 * f64::EPSILON * terms(row, *vertex)) {
                vertex_indices.push(index);
            }
        }
        if vertex_indices.len() >= 3 {
            faces.push(Face {
                halfspace_index,
                vertex_indices,
            });
        }
    }
    faces
}

fn volume(
    kind: VolumeKind,
    vertices: Vec<[f64; 3]>,
    faces: Vec<Face>,
    halfspaces: &[HalfSpace],
) -> ClippedVolume {
    ClippedVolume {
        kind,
        vertices,
        faces,
        halfspaces: halfspaces.to_vec(),
    }
}

fn classify(rows: &[HalfSpace], original: &[HalfSpace]) -> Result<ClippedVolume, ClipError> {
    if rows.is_empty() {
        return Ok(volume(
            VolumeKind::Unbounded,
            Vec::new(),
            Vec::new(),
            original,
        ));
    }
    if !is_feasible(rows)? {
        return Ok(volume(VolumeKind::Empty, Vec::new(), Vec::new(), original));
    }
    if recession_nontrivial(rows) {
        return Ok(volume(
            VolumeKind::Unbounded,
            Vec::new(),
            Vec::new(),
            original,
        ));
    }
    let vertices = enumerate_vertices(rows)?;
    if affine_rank(&vertices) < 3 {
        return Ok(volume(
            VolumeKind::Degenerate,
            vertices,
            Vec::new(),
            original,
        ));
    }
    let faces = supporting_faces(rows, &vertices);
    Ok(volume(VolumeKind::Bounded, vertices, faces, original))
}

/// Tolerances apply to scaled rows: for the computation each row is divided by a
/// power of two that puts its largest normal component in `(0.5, 1]`, or by its
/// length near the ends of the float range. The output keeps the input rows and
/// their indices.
pub fn clip_halfspaces(halfspaces: &[HalfSpace]) -> Result<ClippedVolume, ClipError> {
    if halfspaces.len() > MAX_HALFSPACES {
        return Err(ClipError::CapacityExceeded);
    }
    if halfspaces.iter().any(row_is_nonfinite) {
        return Err(ClipError::NonFiniteInput);
    }
    if halfspaces.iter().any(row_is_zero_normal) {
        return Err(ClipError::ZeroNormal);
    }
    let unit_rows: Vec<HalfSpace> = halfspaces.iter().map(unit_row).collect();
    classify(&unit_rows, halfspaces)
}
