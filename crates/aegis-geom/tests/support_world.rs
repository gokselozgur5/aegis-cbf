use aegis_geom::{ConvexShape, Hull};
use aegis_linalg::{ColVec, Mat};

fn vector([x, y, z]: [f64; 3]) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

#[test]
fn support_matches_explicit_world_vertices() {
    let hull = Hull {
        vertices: [
            vector([0.0, 0.0, 0.0]),
            vector([3.0, 0.0, 1.0]),
            vector([0.0, -4.0, 2.0]),
            vector([-2.0, 1.0, -3.0]),
        ],
        count: 4,
    };
    let rotation = Mat {
        data: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    };
    let direction = vector([1.0, 2.0, -1.0]);
    let rotated = [
        [0.0, 0.0, 0.0],
        [0.0, 3.0, 1.0],
        [4.0, 0.0, 2.0],
        [-1.0, -2.0, -3.0],
    ];

    for translation @ [tx, ty, tz] in [[0.0, 0.0, 0.0], [12.0, 20.0, -8.0], [-12.0, -20.0, 8.0]] {
        let expected = rotated
            .into_iter()
            .map(|[x, y, z]| [x + tx, y + ty, z + tz])
            .max_by(|a, b| {
                let score = |[x, y, z]: [f64; 3]| x + 2.0 * y - z;
                score(*a).total_cmp(&score(*b))
            })
            .unwrap();
        let actual = hull.support_world(&direction, &rotation, &vector(translation));
        assert_eq!(actual, Ok(vector(expected)));
    }
}
