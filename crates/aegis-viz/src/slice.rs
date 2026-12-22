use crate::{ClipError, ClippedVolume};

type Point = [f64; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct PlaneSlice {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[usize; 3]>,
}

fn unit_edge(a: Point, b: Point, [x, y]: [usize; 2]) -> [f64; 2] {
    let mut edge = [b[x] - a[x], b[y] - a[y]];
    if edge.iter().any(|value| value.is_infinite()) {
        edge = [b[x] * 0.5 - a[x] * 0.5, b[y] * 0.5 - a[y] * 0.5];
    }
    let scale = edge[0].abs().max(edge[1].abs());
    if scale > 0.0 {
        edge.map(|value| value / scale)
    } else {
        edge
    }
}

fn turns_left(a: Point, b: Point, c: Point, axes: [usize; 2]) -> bool {
    let [ab_x, ab_y] = unit_edge(a, b, axes);
    let [ac_x, ac_y] = unit_edge(a, c, axes);
    let rising = ab_x * ac_y;
    let falling = ab_y * ac_x;
    rising - falling > f64::EPSILON * 8.0 * (rising.abs() + falling.abs())
}

fn hull_chain(points: impl Iterator<Item = Point>, axes: [usize; 2]) -> Vec<Point> {
    let mut chain = Vec::new();
    for point in points {
        while chain.len() >= 2 {
            let count = chain.len();
            if turns_left(chain[count - 2], chain[count - 1], point, axes) {
                break;
            }
            chain.pop();
        }
        chain.push(point);
    }
    chain
}

fn signed_residual(point: Point, normal: Point, offset: f64) -> f64 {
    (0..3).map(|axis| normal[axis] * point[axis]).sum::<f64>() - offset
}

fn section_points(vertices: &[Point], normal: Point, offset: f64, scale: f64) -> Vec<Point> {
    let mut distances: Vec<f64> = vertices
        .iter()
        .map(|&point| signed_residual(point, normal, offset))
        .collect();
    if distances.iter().any(|distance| !distance.is_finite()) {
        // Use one power-of-two scale for every residual before interpolating.
        let binary_scale = f64::from_bits(scale.max(1.0).to_bits() & (0x7ff_u64 << 52));
        let normal = normal.map(|value| value / binary_scale / 8.0);
        let offset = offset / binary_scale / 8.0;
        for (&point, distance) in vertices.iter().zip(&mut distances) {
            *distance = signed_residual(point, normal, offset);
        }
    }
    // All vertex chords lie within the convex volume, including every edge.
    let mut points = Vec::new();
    for (index, &left) in vertices.iter().enumerate() {
        let first = distances[index];
        if first == 0.0 {
            points.push(left);
            continue;
        }
        for (&right, &second) in vertices[index + 1..].iter().zip(&distances[index + 1..]) {
            if second != 0.0 && first.is_sign_positive() != second.is_sign_positive() {
                let scale = first.abs().max(second.abs());
                let first = first.abs() / scale;
                let fraction = first / (first + second.abs() / scale);
                let point = std::array::from_fn(|axis| {
                    (1.0 - fraction) * left[axis] + fraction * right[axis]
                });
                points.push(point);
            }
        }
    }
    points
}

/// Intersects the convex hull of the displayed vertices with `normal · x = offset`.
/// Volumes without displayed vertices give an empty slice.
pub fn slice_plane(
    volume: &ClippedVolume,
    normal: [f64; 3],
    offset: f64,
) -> Result<PlaneSlice, ClipError> {
    if !offset.is_finite()
        || normal.iter().any(|value| !value.is_finite())
        || volume
            .vertices
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
    {
        return Err(ClipError::NonFiniteInput);
    }
    let dominant = (0..3)
        .max_by(|&left, &right| normal[left].abs().total_cmp(&normal[right].abs()))
        .unwrap();
    let scale = normal[dominant].abs();
    if scale == 0.0 {
        return Err(ClipError::ZeroNormal);
    }
    let [x, y] = [(dominant + 1) % 3, (dominant + 2) % 3];
    let mut points = section_points(&volume.vertices, normal, offset, scale);
    points.sort_by(|left, right| {
        left[x]
            .total_cmp(&right[x])
            .then(left[y].total_cmp(&right[y]))
    });
    points.dedup_by(|left, right| left[x] == right[x] && left[y] == right[y]);
    let vertices = if points.len() <= 2 {
        points
    } else {
        let mut lower = hull_chain(points.iter().copied(), [x, y]);
        let mut upper = hull_chain(points.iter().rev().copied(), [x, y]);
        lower.pop();
        upper.pop();
        lower.extend(upper);
        lower
    };
    let triangles = (1..vertices.len().saturating_sub(1))
        .map(|index| [0, index, index + 1])
        .collect();
    Ok(PlaneSlice {
        vertices,
        triangles,
    })
}
