use aegis_geom::{ConvexShape, Hull, OrientedBox, Sphere, SupportError};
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
        for (row, coordinate) in point.data.iter_mut().enumerate() {
            coordinate[0] += sign * body.half_extents[axis] * body.axes.data[row][axis];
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

fn assert_close(actual: ColVec<3>, expected: ColVec<3>) {
    for ([left], [right]) in actual.data.iter().zip(expected.data.iter()) {
        assert!((left - right).abs() <= 1e-12);
    }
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

#[test]
fn compares_sphere_tilted_box_and_finite_hull_to_extreme_points() {
    let direction = vec3(0.3, -0.4, 0.5);
    let sphere = Sphere {
        center: vec3(1.0, -2.0, 0.5),
        radius: 2.0,
    };
    assert_close(
        sphere.support(&direction).expect("sphere support"),
        sphere_extreme(sphere.center, sphere.radius, direction),
    );

    let body = OrientedBox {
        center: vec3(1.0, 2.0, 3.0),
        axes: Mat {
            data: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5, 1.0, 1.5],
    };
    assert_eq!(body.support(&direction), Ok(box_extreme(&body, direction)));

    let vertices = [
        vec3(0.0, 0.0, 0.0),
        vec3(1.0, 0.0, 0.0),
        vec3(0.0, 2.0, 0.0),
        vec3(0.0, 0.0, 3.0),
        vec3(0.0, 0.0, 0.0),
        vec3(0.0, 0.0, 0.0),
    ];
    let hull = Hull {
        vertices,
        count: 4,
    };
    assert_eq!(
        hull.support(&direction),
        Ok(hull_extreme(&vertices[..4], direction))
    );
}

#[test]
fn resolves_tied_vertices_and_rejects_empty_shapes_and_nonfinite_directions() {
    let direction = vec3(1.0, 0.0, 0.0);
    let vertices = [
        vec3(2.0, 0.0, 0.0),
        vec3(2.0, 1.0, 0.0),
        vec3(0.0, 0.0, 0.0),
        vec3(0.0, 0.0, 0.0),
    ];
    let hull = Hull {
        vertices,
        count: 3,
    };
    let first = hull.support(&direction);
    assert_eq!(first, Ok(vertices[0]));
    assert_eq!(hull.support(&direction), first);
    assert_eq!(first, Ok(hull_extreme(&vertices[..3], direction)));

    let empty = Hull::<4> {
        vertices,
        count: 0,
    };
    assert_eq!(empty.support(&direction), Err(SupportError::EmptyShape));
    let sphere = Sphere {
        center: vec3(0.0, 0.0, 0.0),
        radius: -1.0,
    };
    assert_eq!(sphere.support(&direction), Err(SupportError::EmptyShape));
    assert_eq!(
        hull.support(&vec3(f64::NAN, 0.0, 0.0)),
        Err(SupportError::NonFiniteInput)
    );
    assert_eq!(
        hull.support(&vec3(f64::INFINITY, 0.0, 0.0)),
        Err(SupportError::NonFiniteInput)
    );
}
