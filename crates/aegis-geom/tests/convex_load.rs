//! Cost of convex queries over hulls of 4, 8 and 16 vertices.

use aegis_geom::{gjk_distance, GjkOutcome, Hull, OrientedBox};
use aegis_linalg::{ColVec, Mat};

/// Hull placements against the box: separating gap, negative when overlapping.
const GAPS: [f64; 3] = [1.0, 0.0, -0.1];

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

/// A regular tetrahedron for four vertices, else a spiral over a sphere.
fn hull<const N: usize>(gap: f64) -> Hull<N> {
    let vertices: [ColVec<3>; N] = core::array::from_fn(|i| {
        if N == 4 {
            let sign = |minus: bool| if minus { -0.25 } else { 0.25 };
            return vec3(sign(i >= 2), sign(i % 2 == 1), sign(i == 1 || i == 2));
        }
        let z = 1.0 - (2 * i + 1) as f64 / N as f64;
        let (sin, cos) = (2.4 * i as f64).sin_cos();
        let ring = 0.4 * (1.0 - z * z).sqrt();
        vec3(ring * cos, ring * sin, 0.4 * z)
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
    measure::<8>();
    measure::<16>();
}
