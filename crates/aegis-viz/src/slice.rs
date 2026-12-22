use crate::{ClipError, ClippedVolume};

const TOLERANCE: f64 = 1.0e-12;

type Point = [f64; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct PlaneSlice {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[usize; 3]>,
}

fn turns_left(a: Point, b: Point, c: Point, [x, y]: [usize; 2]) -> bool {
    let rising = (b[x] - a[x]) * (c[y] - a[y]);
    let falling = (b[y] - a[y]) * (c[x] - a[x]);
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

fn section_points(vertices: &[Point], normal: Point, offset: f64) -> Vec<Point> {
    let distances: Vec<f64> = vertices
        .iter()
        .map(|point| (0..3).map(|axis| normal[axis] * point[axis]).sum::<f64>() - offset)
        .collect();
    // All vertex chords lie within the convex volume, including every edge.
    let mut points = Vec::new();
    for (index, &left) in vertices.iter().enumerate() {
        let first = distances[index];
        if first.abs() <= TOLERANCE {
            points.push(left);
            continue;
        }
        for (&right, &second) in vertices[index + 1..].iter().zip(&distances[index + 1..]) {
            if second.abs() > TOLERANCE && first.is_sign_positive() != second.is_sign_positive() {
                let fraction = first.abs() / (first.abs() + second.abs());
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
    let mut points = section_points(
        &volume.vertices,
        normal.map(|value| value / scale),
        offset / scale,
    );
    points.sort_by(|left, right| {
        left[x]
            .total_cmp(&right[x])
            .then(left[y].total_cmp(&right[y]))
    });
    points.dedup_by(|left, right| {
        (left[x] - right[x]).abs() <= TOLERANCE && (left[y] - right[y]).abs() <= TOLERANCE
    });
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
