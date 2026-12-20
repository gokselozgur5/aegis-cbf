use aegis_geom::{minkowski_support, ConvexShape, Hull, SupportWitnessMap};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn subtract(left: ColVec<3>, right: ColVec<3>) -> ColVec<3> {
    vec3(
        left.data[0][0] - right.data[0][0],
        left.data[1][0] - right.data[1][0],
        left.data[2][0] - right.data[2][0],
    )
}

fn recover(hull: &Hull<4>, index: usize) -> ColVec<3> {
    hull.vertices[index]
}

#[test]
fn recovers_both_source_vertices_from_duplicated_extrema() {
    let direction = vec3(1.0, 0.0, 0.0);
    let left = Hull {
        vertices: [
            vec3(0.0, 1.0, 0.0),
            vec3(1.0, 0.0, 0.0),
            vec3(1.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        count: 3,
    };
    let right = Hull {
        vertices: [
            vec3(0.0, -1.0, 0.0),
            vec3(-1.0, 0.0, 0.0),
            vec3(-1.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        count: 3,
    };
    let pair = minkowski_support(&left, &right, &direction).expect("minkowski support");
    let left_vertex = recover(&left, pair.left.index);
    let right_vertex = recover(&right, pair.right.index);
    assert_eq!(pair.left.index, 1);
    assert_eq!(pair.right.index, 1);
    assert_eq!(left_vertex, pair.left.point);
    assert_eq!(right_vertex, pair.right.point);
    assert_eq!(pair.difference, subtract(left_vertex, right_vertex));
    assert_eq!(left_vertex, vec3(1.0, 0.0, 0.0));
    assert_eq!(right_vertex, vec3(-1.0, 0.0, 0.0));

    let permuted_left = permute_hull(&left, [2, 0, 1]);
    let permuted_right = permute_hull(&right, [2, 0, 1]);
    let permuted_pair = minkowski_support(&permuted_left, &permuted_right, &direction)
        .expect("permuted minkowski support");
    let permuted_left_vertex = recover(&permuted_left, permuted_pair.left.index);
    let permuted_right_vertex = recover(&permuted_right, permuted_pair.right.index);
    assert_eq!(permuted_left_vertex, permuted_pair.left.point);
    assert_eq!(permuted_right_vertex, permuted_pair.right.point);
    assert_eq!(
        permuted_pair.difference,
        subtract(permuted_left_vertex, permuted_right_vertex)
    );
    assert_eq!(permuted_left_vertex, left_vertex);
    assert_eq!(permuted_right_vertex, right_vertex);
}

fn permute_hull(hull: &Hull<4>, order: [usize; 3]) -> Hull<4> {
    Hull {
        vertices: [
            hull.vertices[order[0]],
            hull.vertices[order[1]],
            hull.vertices[order[2]],
            hull.vertices[3],
        ],
        count: 3,
    }
}

#[test]
fn resolves_tied_vertices_after_permuting_input_order() {
    let direction = vec3(1.0, 0.0, 0.0);
    let hull = Hull {
        vertices: [
            vec3(2.0, 1.0, 0.0),
            vec3(2.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
            vec3(0.0, 0.0, 0.0),
        ],
        count: 3,
    };
    let first = hull.support_witness(&direction).expect("first witness");
    let recovered = recover(&hull, first.index);
    assert_eq!(recovered, first.point);
    assert_eq!(recovered, vec3(2.0, 0.0, 0.0));
    assert_eq!(
        hull.support(&direction).expect("first support"),
        first.point
    );

    let permuted = permute_hull(&hull, [2, 0, 1]);
    let second = permuted
        .support_witness(&direction)
        .expect("permuted witness");
    let permuted_vertex = recover(&permuted, second.index);
    assert_eq!(permuted_vertex, second.point);
    assert_eq!(permuted_vertex, recovered);
    assert_eq!(
        permuted.support(&direction).expect("permuted support"),
        second.point
    );
}
