use aegis_geom::{reduce_simplex, ClosestFeature, Simplex, SimplexError};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn simplex(points: [ColVec<3>; 4], count: usize) -> Simplex {
    Simplex { points, count }
}

fn reconstruct(body: &Simplex, weights: [f64; 4]) -> ColVec<3> {
    let mut point = vec3(0.0, 0.0, 0.0);
    for index in 0..body.count {
        for axis in 0..3 {
            point.data[axis][0] += weights[index] * body.points[index].data[axis][0];
        }
    }
    point
}

fn assert_weights(actual: [f64; 4], expected: [f64; 4]) {
    for (left, right) in actual.iter().zip(expected.iter()) {
        assert!((left - right).abs() <= 1e-12);
        assert!(left.is_finite());
    }
}

fn assert_point(actual: ColVec<3>, expected: ColVec<3>) {
    for ([left], [right]) in actual.data.iter().zip(expected.data.iter()) {
        assert!((left - right).abs() <= 1e-12);
        assert!(left.is_finite());
    }
}

fn assert_feature(body: &Simplex, feature: &ClosestFeature, weights: [f64; 4], point: ColVec<3>) {
    assert_weights(feature.weights, weights);
    assert_point(feature.point, point);
    assert_point(feature.point, reconstruct(body, weights));
}

#[test]
fn reduces_vertex_edge_face_and_tetra_regions_to_known_weights() {
    let vertex = simplex(
        [
            vec3(2.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        1,
    );
    let vertex_feature = reduce_simplex(&vertex).expect("vertex");
    assert_feature(
        &vertex,
        &vertex_feature,
        [1.0, 0.0, 0.0, 0.0],
        vec3(2.0, 0.0, 0.0),
    );

    let edge = simplex(
        [
            vec3(-1.0, 2.0, 0.0),
            vec3(1.0, 2.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        2,
    );
    let edge_feature = reduce_simplex(&edge).expect("edge");
    assert_feature(
        &edge,
        &edge_feature,
        [0.5, 0.5, 0.0, 0.0],
        vec3(0.0, 2.0, 0.0),
    );

    let face = simplex(
        [
            vec3(1.0, 0.0, 1.0),
            vec3(-1.0, 1.0, 1.0),
            vec3(-1.0, -1.0, 1.0),
            vec3(0.0, 0.0, 0.0),
        ],
        3,
    );
    let face_feature = reduce_simplex(&face).expect("face");
    assert_feature(
        &face,
        &face_feature,
        [0.5, 0.25, 0.25, 0.0],
        vec3(0.0, 0.0, 1.0),
    );

    let tetra = simplex(
        [
            vec3(1.0, 1.0, 1.0),
            vec3(1.0, -1.0, -1.0),
            vec3(-1.0, 1.0, -1.0),
            vec3(-1.0, -1.0, 1.0),
        ],
        4,
    );
    let tetra_feature = reduce_simplex(&tetra).expect("tetra");
    assert_feature(
        &tetra,
        &tetra_feature,
        [0.25, 0.25, 0.25, 0.25],
        vec3(0.0, 0.0, 0.0),
    );
}

#[test]
fn handles_repeated_vertices_and_collinear_features_without_nan_weights() {
    let repeated_edge = simplex(
        [
            vec3(1.0, 0.0, 0.0),
            vec3(1.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        2,
    );
    let repeated_edge_feature = reduce_simplex(&repeated_edge).expect("repeated edge");
    assert_feature(
        &repeated_edge,
        &repeated_edge_feature,
        [1.0, 0.0, 0.0, 0.0],
        vec3(1.0, 0.0, 0.0),
    );

    let repeated_face = simplex(
        [
            vec3(0.0, 1.0, 0.0),
            vec3(0.0, 1.0, 0.0),
            vec3(1.0, 1.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        3,
    );
    let repeated_face_feature = reduce_simplex(&repeated_face).expect("repeated face");
    assert_feature(
        &repeated_face,
        &repeated_face_feature,
        [1.0, 0.0, 0.0, 0.0],
        vec3(0.0, 1.0, 0.0),
    );

    let collinear = simplex(
        [
            vec3(-2.0, 1.0, 0.0),
            vec3(0.0, 1.0, 0.0),
            vec3(2.0, 1.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        3,
    );
    let collinear_feature = reduce_simplex(&collinear).expect("collinear");
    assert_feature(
        &collinear,
        &collinear_feature,
        [0.0, 1.0, 0.0, 0.0],
        vec3(0.0, 1.0, 0.0),
    );
}

#[test]
fn rejects_invalid_simplices_and_reduces_an_exterior_tetra_face() {
    let empty = simplex([vec3(0.0, 0.0, 0.0); 4], 0);
    assert_eq!(reduce_simplex(&empty), Err(SimplexError::EmptySimplex));
    let oversized = simplex([vec3(1.0, 0.0, 0.0); 4], 5);
    assert_eq!(
        reduce_simplex(&oversized),
        Err(SimplexError::CapacityExceeded)
    );
    let nonfinite = simplex(
        [
            vec3(f64::NAN, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        1,
    );
    assert_eq!(
        reduce_simplex(&nonfinite),
        Err(SimplexError::NonFiniteInput)
    );

    let vertex_edge = simplex(
        [
            vec3(1.0, 2.0, 0.0),
            vec3(2.0, 2.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        2,
    );
    let vertex_edge_feature = reduce_simplex(&vertex_edge).expect("edge vertex");
    assert_feature(
        &vertex_edge,
        &vertex_edge_feature,
        [1.0, 0.0, 0.0, 0.0],
        vec3(1.0, 2.0, 0.0),
    );

    let exterior = simplex(
        [
            vec3(1.0, 0.0, 1.0),
            vec3(-1.0, 1.0, 1.0),
            vec3(-1.0, -1.0, 1.0),
            vec3(0.0, 0.0, 2.0),
        ],
        4,
    );
    let exterior_feature = reduce_simplex(&exterior).expect("exterior tetra");
    assert_feature(
        &exterior,
        &exterior_feature,
        [0.5, 0.25, 0.25, 0.0],
        vec3(0.0, 0.0, 1.0),
    );
}

#[test]
fn reduces_a_sliver_triangle_to_its_interior_point() {
    let sliver = simplex(
        [
            vec3(-1.0, -2.5e-7, 1.0),
            vec3(1.0, -2.5e-7, 1.0),
            vec3(0.0, 1e-6 - 2.5e-7, 1.0),
            vec3(0.0, 0.0, 0.0),
        ],
        3,
    );
    let feature = reduce_simplex(&sliver).expect("sliver");
    assert_feature(
        &sliver,
        &feature,
        [0.375, 0.375, 0.25, 0.0],
        vec3(0.0, 0.0, 1.0),
    );
}

#[test]
fn falls_back_to_faces_when_flat_tetra_weights_are_negative() {
    let flat = simplex(
        [
            vec3(0.0, 0.5, 1.15),
            vec3(0.4, 0.2, 1.1),
            vec3(0.9, 0.3, 1.1800000000000002),
            vec3(-0.9, -0.7, 0.7000000000000001),
        ],
        4,
    );
    let feature = reduce_simplex(&flat).expect("flat tetra");
    assert!((feature.weights.iter().sum::<f64>() - 1.0).abs() <= 1e-12);
    assert_weights(
        feature.weights,
        [0.0, 0.0, 0.4438081603435934, 0.5561918396564066],
    );
    assert_point(
        feature.point,
        vec3(-0.1011453113815319, -0.2561918396564066, 0.9130279169649249),
    );
}

#[test]
fn keeps_the_closest_point_of_a_flat_tetrahedron() {
    let inside_hull = [
        vec3(-0.6, 0.9, -1.29),
        vec3(0.5, -1.0, 1.3),
        vec3(0.2, 0.5, -0.29),
        vec3(-0.0, 0.1, -0.09000000000000001),
    ];
    let outside_hull = [
        vec3(-0.5, 0.9, -0.15000000000000002),
        vec3(-0.8, 0.7, 0.13),
        vec3(-0.1, 0.1, 0.009999999999999995),
        vec3(0.1, 0.5, -0.31),
    ];
    for (points, expected) in [(inside_hull, 0.0), (outside_hull, 0.14177446878757827)] {
        let feature = reduce_simplex(&simplex(points, 4)).expect("flat tetra");
        let squared: f64 = feature.point.data.iter().map(|row| row[0] * row[0]).sum();
        assert!((squared.sqrt() - expected).abs() <= 1e-12);
    }
}
