use crate::support::finite_vec;
use aegis_linalg::{ColVec, Mat};

/// Failure to reduce a bounded Minkowski simplex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimplexError {
    /// A live simplex vertex is NaN or infinite.
    NonFiniteInput,
    /// The simplex has no live vertices.
    EmptySimplex,
    /// The live vertex count exceeds the four-slot capacity.
    CapacityExceeded,
    /// An intermediate or closest-feature coordinate left the finite range.
    NonFiniteResult,
}

/// Bounded Minkowski simplex with at most four vertices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Simplex {
    /// Candidate vertices in insertion order.
    pub points: [ColVec<3>; 4],
    /// Live vertex count. Valid values are 1 through 4.
    pub count: usize,
}

/// Closest feature of a simplex to the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosestFeature {
    /// Closest point on the reduced feature to the origin.
    pub point: ColVec<3>,
    /// Barycentric weights aligned with the original simplex vertices.
    pub weights: [f64; 4],
    /// Simplex reduced to the vertices that carry positive weight.
    pub reduced: Simplex,
}

fn require_simplex(simplex: &Simplex) -> Result<(), SimplexError> {
    if simplex.count == 0 {
        return Err(SimplexError::EmptySimplex);
    }
    if simplex.count > 4 {
        return Err(SimplexError::CapacityExceeded);
    }
    if simplex.points[..simplex.count]
        .iter()
        .any(|point| !finite_vec(point))
    {
        return Err(SimplexError::NonFiniteInput);
    }
    Ok(())
}

fn zero_vec() -> ColVec<3> {
    Mat {
        data: [[0.0], [0.0], [0.0]],
    }
}

fn checked_zip(
    left: &ColVec<3>,
    right: &ColVec<3>,
    op: fn(f64, f64) -> f64,
) -> Result<ColVec<3>, SimplexError> {
    let mut result = zero_vec();
    for (([value], [left_value]), [right_value]) in result
        .data
        .iter_mut()
        .zip(left.data.iter())
        .zip(right.data.iter())
    {
        *value = op(*left_value, *right_value);
        if !value.is_finite() {
            return Err(SimplexError::NonFiniteResult);
        }
    }
    Ok(result)
}

fn sub(left: &ColVec<3>, right: &ColVec<3>) -> Result<ColVec<3>, SimplexError> {
    checked_zip(left, right, |a, b| a - b)
}

fn add(left: &ColVec<3>, right: &ColVec<3>) -> Result<ColVec<3>, SimplexError> {
    checked_zip(left, right, |a, b| a + b)
}

fn scale(vector: &ColVec<3>, factor: f64) -> Result<ColVec<3>, SimplexError> {
    if !factor.is_finite() {
        return Err(SimplexError::NonFiniteResult);
    }
    let mut scaled = zero_vec();
    for ([value], [component]) in scaled.data.iter_mut().zip(vector.data.iter()) {
        *value = component * factor;
        if !value.is_finite() {
            return Err(SimplexError::NonFiniteResult);
        }
    }
    Ok(scaled)
}

fn dot(left: &ColVec<3>, right: &ColVec<3>) -> Result<f64, SimplexError> {
    let mut sum = 0.0;
    for ([a], [b]) in left.data.iter().zip(right.data.iter()) {
        sum += a * b;
    }
    if sum.is_finite() {
        Ok(sum)
    } else {
        Err(SimplexError::NonFiniteResult)
    }
}

fn same_point(left: &ColVec<3>, right: &ColVec<3>) -> bool {
    left.data
        .iter()
        .zip(right.data.iter())
        .all(|([left_value], [right_value])| left_value == right_value)
}

fn cross(left: &ColVec<3>, right: &ColVec<3>) -> Result<ColVec<3>, SimplexError> {
    let mut product = zero_vec();
    product.data[0][0] = left.data[1][0] * right.data[2][0] - left.data[2][0] * right.data[1][0];
    product.data[1][0] = left.data[2][0] * right.data[0][0] - left.data[0][0] * right.data[2][0];
    product.data[2][0] = left.data[0][0] * right.data[1][0] - left.data[1][0] * right.data[0][0];
    if product.data.iter().all(|[value]| value.is_finite()) {
        Ok(product)
    } else {
        Err(SimplexError::NonFiniteResult)
    }
}

fn combine(points: &[ColVec<3>], weights: &[f64]) -> Result<ColVec<3>, SimplexError> {
    let mut point = zero_vec();
    for (vertex, weight) in points.iter().zip(weights.iter()) {
        point = add(&point, &scale(vertex, *weight)?)?;
    }
    Ok(point)
}

fn pack_feature(simplex: &Simplex, weights: [f64; 4]) -> Result<ClosestFeature, SimplexError> {
    let mut reduced = Simplex {
        points: [zero_vec(); 4],
        count: 0,
    };
    let mut cleaned = [0.0; 4];
    for index in 0..simplex.count {
        let weight = if weights[index] > 0.0 {
            weights[index]
        } else {
            0.0
        };
        cleaned[index] = weight;
        if weight > 0.0 {
            reduced.points[reduced.count] = simplex.points[index];
            reduced.count += 1;
        }
    }
    Ok(ClosestFeature {
        point: combine(&simplex.points[..simplex.count], &cleaned[..simplex.count])?,
        weights: cleaned,
        reduced,
    })
}

fn closest_vertex(simplex: &Simplex) -> Result<ClosestFeature, SimplexError> {
    pack_feature(simplex, [1.0, 0.0, 0.0, 0.0])
}

fn closest_edge(simplex: &Simplex) -> Result<ClosestFeature, SimplexError> {
    let a = &simplex.points[0];
    let b = &simplex.points[1];
    if same_point(a, b) {
        return closest_vertex(simplex);
    }
    let ab = sub(b, a)?;
    let denom = dot(&ab, &ab)?;
    if !denom.is_finite() || denom <= 0.0 {
        return closest_vertex(simplex);
    }
    let t = -dot(a, &ab)? / denom;
    if !t.is_finite() {
        return Err(SimplexError::NonFiniteResult);
    }
    if t <= 0.0 {
        pack_feature(simplex, [1.0, 0.0, 0.0, 0.0])
    } else if t >= 1.0 {
        pack_feature(simplex, [0.0, 1.0, 0.0, 0.0])
    } else {
        pack_feature(simplex, [1.0 - t, t, 0.0, 0.0])
    }
}

fn two_point(a: ColVec<3>, b: ColVec<3>) -> Simplex {
    Simplex {
        points: [a, b, zero_vec(), zero_vec()],
        count: 2,
    }
}

fn lift_edge(feature: ClosestFeature, first: usize, second: usize) -> [f64; 4] {
    let mut weights = [0.0; 4];
    weights[first] = feature.weights[0];
    weights[second] = feature.weights[1];
    weights
}

fn closest_pair(
    simplex: &Simplex,
    first: usize,
    second: usize,
) -> Result<ClosestFeature, SimplexError> {
    let edge = two_point(simplex.points[first], simplex.points[second]);
    let feature = closest_edge(&edge)?;
    pack_feature(simplex, lift_edge(feature, first, second))
}

fn collapse_triangle(simplex: &Simplex) -> Result<Option<ClosestFeature>, SimplexError> {
    let a = &simplex.points[0];
    let b = &simplex.points[1];
    let c = &simplex.points[2];
    if same_point(a, b) && same_point(a, c) {
        return Ok(Some(closest_vertex(simplex)?));
    }
    if same_point(a, b) {
        return Ok(Some(closest_pair(simplex, 0, 2)?));
    }
    if same_point(a, c) || same_point(b, c) {
        return Ok(Some(closest_pair(simplex, 0, 1)?));
    }
    Ok(None)
}

struct TriangleDots {
    d1: f64,
    d2: f64,
    d3: f64,
    d4: f64,
    d5: f64,
    d6: f64,
}

fn triangle_dots(simplex: &Simplex) -> Result<TriangleDots, SimplexError> {
    let a = &simplex.points[0];
    let b = &simplex.points[1];
    let c = &simplex.points[2];
    let ab = sub(b, a)?;
    let ac = sub(c, a)?;
    Ok(TriangleDots {
        d1: -dot(&ab, a)?,
        d2: -dot(&ac, a)?,
        d3: -dot(&ab, b)?,
        d4: -dot(&ac, b)?,
        d5: -dot(&ab, c)?,
        d6: -dot(&ac, c)?,
    })
}

fn triangle_vertex_or_edge(
    simplex: &Simplex,
    dots: &TriangleDots,
) -> Result<Option<ClosestFeature>, SimplexError> {
    if dots.d1 <= 0.0 && dots.d2 <= 0.0 {
        return Ok(Some(pack_feature(simplex, [1.0, 0.0, 0.0, 0.0])?));
    }
    if dots.d3 >= 0.0 && dots.d4 <= dots.d3 {
        return Ok(Some(pack_feature(simplex, [0.0, 1.0, 0.0, 0.0])?));
    }
    let vc = dots.d1 * dots.d4 - dots.d3 * dots.d2;
    if vc <= 0.0 && dots.d1 >= 0.0 && dots.d3 <= 0.0 {
        return Ok(Some(closest_pair(simplex, 0, 1)?));
    }
    if dots.d6 >= 0.0 && dots.d5 <= dots.d6 {
        return Ok(Some(pack_feature(simplex, [0.0, 0.0, 1.0, 0.0])?));
    }
    let vb = dots.d5 * dots.d2 - dots.d1 * dots.d6;
    if vb <= 0.0 && dots.d2 >= 0.0 && dots.d6 <= 0.0 {
        return Ok(Some(closest_pair(simplex, 0, 2)?));
    }
    let va = dots.d3 * dots.d6 - dots.d5 * dots.d4;
    if va <= 0.0 && (dots.d4 - dots.d3) >= 0.0 && (dots.d5 - dots.d6) >= 0.0 {
        return Ok(Some(closest_pair(simplex, 1, 2)?));
    }
    Ok(None)
}

fn squared_distance(point: &ColVec<3>) -> Result<f64, SimplexError> {
    dot(point, point)
}

fn closer_feature(
    best: ClosestFeature,
    candidate: ClosestFeature,
) -> Result<ClosestFeature, SimplexError> {
    if squared_distance(&candidate.point)? < squared_distance(&best.point)? {
        Ok(candidate)
    } else {
        Ok(best)
    }
}

fn closest_triangle_edges(simplex: &Simplex) -> Result<ClosestFeature, SimplexError> {
    let ab = closest_pair(simplex, 0, 1)?;
    let ac = closest_pair(simplex, 0, 2)?;
    let bc = closest_pair(simplex, 1, 2)?;
    closer_feature(closer_feature(ab, ac)?, bc)
}

/// Orthogonal projection of the origin, if it falls inside the triangle.
///
/// Projecting along the triangle height keeps the weights accurate on slivers.
fn projected_interior(simplex: &Simplex) -> Result<Option<ClosestFeature>, SimplexError> {
    let a = &simplex.points[0];
    let ab = sub(&simplex.points[1], a)?;
    let ac = sub(&simplex.points[2], a)?;
    let ab_sq = dot(&ab, &ab)?;
    if ab_sq <= 0.0 {
        return Ok(None);
    }
    let along = dot(&ac, &ab)? / ab_sq;
    let height = sub(&ac, &scale(&ab, along)?)?;
    let height_sq = dot(&height, &height)?;
    if height_sq <= 0.0 {
        return Ok(None);
    }
    let w = -dot(a, &height)? / height_sq;
    let v = -dot(a, &ab)? / ab_sq - w * along;
    let u = 1.0 - v - w;
    if [u, v, w].iter().all(|x| x.is_finite() && *x > 0.0) {
        pack_feature(simplex, [u, v, w, 0.0]).map(Some)
    } else {
        Ok(None)
    }
}

fn closest_triangle(simplex: &Simplex) -> Result<ClosestFeature, SimplexError> {
    if let Some(feature) = collapse_triangle(simplex)? {
        return Ok(feature);
    }
    let dots = triangle_dots(simplex)?;
    if let Some(feature) = triangle_vertex_or_edge(simplex, &dots)? {
        return Ok(feature);
    }
    match projected_interior(simplex)? {
        Some(interior) => Ok(interior),
        None => closest_triangle_edges(simplex),
    }
}

fn three_point(a: ColVec<3>, b: ColVec<3>, c: ColVec<3>) -> Simplex {
    Simplex {
        points: [a, b, c, zero_vec()],
        count: 3,
    }
}

fn lift_face(feature: ClosestFeature, i: usize, j: usize, k: usize) -> [f64; 4] {
    let mut weights = [0.0; 4];
    weights[i] = feature.weights[0];
    weights[j] = feature.weights[1];
    weights[k] = feature.weights[2];
    weights
}

fn closest_face(
    simplex: &Simplex,
    i: usize,
    j: usize,
    k: usize,
) -> Result<ClosestFeature, SimplexError> {
    let face = three_point(simplex.points[i], simplex.points[j], simplex.points[k]);
    let feature = closest_triangle(&face)?;
    pack_feature(simplex, lift_face(feature, i, j, k))
}

fn origin_same_side(
    a: &ColVec<3>,
    b: &ColVec<3>,
    c: &ColVec<3>,
    opposite: &ColVec<3>,
) -> Result<bool, SimplexError> {
    let normal = cross(&sub(b, a)?, &sub(c, a)?)?;
    let area_sq = dot(&normal, &normal)?;
    if !area_sq.is_finite() || area_sq <= 0.0 {
        return Ok(false);
    }
    let side_opposite = dot(&normal, &sub(opposite, a)?)?;
    let side_origin = -dot(&normal, a)?;
    Ok(side_opposite * side_origin > 0.0)
}

fn origin_inside_tetra(simplex: &Simplex) -> Result<bool, SimplexError> {
    let p = &simplex.points;
    Ok(origin_same_side(&p[0], &p[1], &p[2], &p[3])?
        && origin_same_side(&p[0], &p[1], &p[3], &p[2])?
        && origin_same_side(&p[0], &p[2], &p[3], &p[1])?
        && origin_same_side(&p[1], &p[2], &p[3], &p[0])?)
}

fn tetra_weights(simplex: &Simplex) -> Result<Option<[f64; 4]>, SimplexError> {
    let a = &simplex.points[0];
    let v0 = sub(&simplex.points[1], a)?;
    let v1 = sub(&simplex.points[2], a)?;
    let v2 = sub(&simplex.points[3], a)?;
    let rhs = scale(a, -1.0)?;
    let denom = dot(&v0, &cross(&v1, &v2)?)?;
    if !denom.is_finite() || denom == 0.0 {
        return Ok(None);
    }
    let u = dot(&rhs, &cross(&v1, &v2)?)? / denom;
    let v = dot(&v0, &cross(&rhs, &v2)?)? / denom;
    let w = dot(&v0, &cross(&v1, &rhs)?)? / denom;
    let t = 1.0 - u - v - w;
    if ![t, u, v, w].iter().all(|weight| weight.is_finite()) {
        return Err(SimplexError::NonFiniteResult);
    }
    Ok(Some([t, u, v, w]))
}

fn closest_tetra_faces(simplex: &Simplex) -> Result<ClosestFeature, SimplexError> {
    let abc = closest_face(simplex, 0, 1, 2)?;
    let abd = closest_face(simplex, 0, 1, 3)?;
    let acd = closest_face(simplex, 0, 2, 3)?;
    let bcd = closest_face(simplex, 1, 2, 3)?;
    closer_feature(closer_feature(closer_feature(abc, abd)?, acd)?, bcd)
}

fn closest_tetra(simplex: &Simplex) -> Result<ClosestFeature, SimplexError> {
    if origin_inside_tetra(simplex)? {
        if let Some(weights) = tetra_weights(simplex)? {
            return pack_feature(simplex, weights);
        }
    }
    closest_tetra_faces(simplex)
}

/// Reduces a bounded Minkowski simplex to the feature closest to the origin.
pub fn reduce_simplex(simplex: &Simplex) -> Result<ClosestFeature, SimplexError> {
    require_simplex(simplex)?;
    match simplex.count {
        1 => closest_vertex(simplex),
        2 => closest_edge(simplex),
        3 => closest_triangle(simplex),
        4 => closest_tetra(simplex),
        _ => Err(SimplexError::CapacityExceeded),
    }
}
