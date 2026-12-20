use aegis_geom::OrientedBox;
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn dot(left: ColVec<3>, right: ColVec<3>) -> f64 {
    left.data[0][0] * right.data[0][0]
        + left.data[1][0] * right.data[1][0]
        + left.data[2][0] * right.data[2][0]
}

fn sphere_extreme(center: ColVec<3>, radius: f64, direction: ColVec<3>) -> ColVec<3> {
    let length = dot(direction, direction).sqrt();
    vec3(
        center.data[0][0] + radius * direction.data[0][0] / length,
        center.data[1][0] + radius * direction.data[1][0] / length,
        center.data[2][0] + radius * direction.data[2][0] / length,
    )
}

fn box_vertex(body: &OrientedBox, mask: usize) -> ColVec<3> {
    let mut point = body.center;
    for axis in 0..3 {
        let sign = if mask & (1 << axis) == 0 { -1.0 } else { 1.0 };
        for row in 0..3 {
            point.data[row][0] += sign * body.half_extents[axis] * body.axes.data[row][axis];
        }
    }
    point
}

fn box_extreme(body: &OrientedBox, direction: ColVec<3>) -> ColVec<3> {
    let mut best = box_vertex(body, 0);
    let mut best_dot = dot(best, direction);
    for mask in 1..8 {
        let candidate = box_vertex(body, mask);
        let candidate_dot = dot(candidate, direction);
        if candidate_dot > best_dot {
            best = candidate;
            best_dot = candidate_dot;
        }
    }
    best
}

fn hull_extreme(vertices: &[ColVec<3>], direction: ColVec<3>) -> ColVec<3> {
    let mut best = vertices[0];
    let mut best_dot = dot(best, direction);
    for vertex in vertices.iter().skip(1) {
        let candidate_dot = dot(*vertex, direction);
        if candidate_dot > best_dot {
            best = *vertex;
            best_dot = candidate_dot;
        }
    }
    best
}
