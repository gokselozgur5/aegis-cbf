//! Cost of convex queries over hulls of 4 vertices.

use aegis_geom::{gjk_distance, GjkOutcome, Hull, OrientedBox};
use aegis_linalg::{ColVec, Mat};

/// Hull placements against the box: separating gap, negative when overlapping.
const GAPS: [f64; 3] = [1.0, 0.0, -0.1];

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

/// A regular tetrahedron with edges along the diagonals of the box faces.
fn hull<const N: usize>(gap: f64) -> Hull<N> {
    let vertices: [ColVec<3>; N] = core::array::from_fn(|i| {
        let sign = |minus: bool| if minus { -0.25 } else { 0.25 };
        vec3(sign(i >= 2), sign(i % 2 == 1), sign(i == 1 || i == 2))
    });
    // Puts the lowest x exactly `gap` beyond the box face at x = 0.5.
    let lowest = vertices
        .iter()
        .fold(f64::MAX, |low, v| low.min(v.data[0][0]));
    let mut moved = vertices;
    for vertex in &mut moved {
        vertex.data[0][0] += 0.5 + gap - lowest;
    }
    Hull {
        vertices: moved,
        count: N,
    }
}

fn expected(gap: f64, outcome: GjkOutcome) -> bool {
    match outcome {
        GjkOutcome::Separated { distance, .. } => gap > 0.0 && (distance - gap).abs() <= 1e-9,
        GjkOutcome::Touching { .. } => gap <= 0.0,
        GjkOutcome::Unresolved(_) => false,
    }
}

fn measure<const N: usize>() {
    let cube = OrientedBox {
        center: vec3(0.0, 0.0, 0.0),
        axes: Mat {
            data: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        },
        half_extents: [0.5; 3],
    };
    for gap in GAPS {
        let outcome = gjk_distance(&hull::<N>(gap), &cube, 64).unwrap();
        assert!(
            expected(gap, outcome),
            "{N} vertices, gap {gap}: {outcome:?}"
        );
    }
}

#[test]
fn hull_queries_classify_each_placement() {
    measure::<4>();
}
