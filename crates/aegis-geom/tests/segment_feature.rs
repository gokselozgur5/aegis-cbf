use aegis_geom::{reduce_simplex, Simplex};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

#[test]
fn closest_point_transitions_continuously_from_edge_to_face() {
    // A query at (0, y, 1) projects onto the edge for y < 0 and into the
    // triangle for 0 < y < 1. Translate the triangle so the query is the origin.
    for step in [0.125_f64, 0.015625, 0.001953125] {
        for y in [-step, 0.0, step] {
            let simplex = Simplex {
                points: [
                    vec3(-1.0, -y, -1.0),
                    vec3(1.0, -y, -1.0),
                    vec3(0.0, 1.0 - y, -1.0),
                    vec3(0.0, 0.0, 0.0),
                ],
                count: 3,
            };
            let closest = reduce_simplex(&simplex).expect("closest triangle feature");

            let edge_gap = y.min(0.0);
            let expected_squared_distance = 1.0 + edge_gap * edge_gap;
            let actual_squared_distance = closest.point.data.iter().map(|[v]| v * v).sum::<f64>();
            assert!((actual_squared_distance - expected_squared_distance).abs() < 1.0e-12);
            assert!((actual_squared_distance - 1.0).abs() <= step * step + 1.0e-12);

            assert_eq!(closest.weights[3], 0.0);
            assert!(closest.weights[..3].iter().all(|w| (0.0..=1.0).contains(w)));
            assert!((closest.weights.iter().sum::<f64>() - 1.0).abs() < 1.0e-12);
            assert!((closest.weights[2] - y.max(0.0)).abs() < 1.0e-12);
            for (axis, [coordinate]) in closest.point.data.iter().enumerate() {
                let rebuilt = simplex
                    .points
                    .iter()
                    .zip(closest.weights)
                    .map(|(vertex, weight)| vertex.data[axis][0] * weight)
                    .sum::<f64>();
                assert!((coordinate - rebuilt).abs() < 1.0e-12);
            }
        }
    }
}
