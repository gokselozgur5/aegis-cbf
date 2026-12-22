use aegis_viz::{clip_halfspaces, slice_plane, ClippedVolume, HalfSpace};

fn cube() -> ClippedVolume {
    let rows: Vec<_> = (0..3)
        .flat_map(|axis| {
            [-1.0_f64, 1.0].map(move |sign| {
                let mut normal = [0.0; 3];
                normal[axis] = sign;
                HalfSpace {
                    normal,
                    offset: sign.max(0.0),
                }
            })
        })
        .collect();
    clip_halfspaces(&rows).unwrap()
}

#[test]
fn oblique_slice_matches_analytic_triangle() {
    let section = slice_plane(&cube(), [1.0; 3], 1.0).unwrap();
    assert_eq!(section.vertices.len(), 3);
    assert_eq!(section.triangles.len(), 1);
    let [first, second, third] = section.triangles[0].map(|index| section.vertices[index]);
    let a: [f64; 3] = std::array::from_fn(|axis| second[axis] - first[axis]);
    let b: [f64; 3] = std::array::from_fn(|axis| third[axis] - first[axis]);
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let area = cross.iter().map(|value| value * value).sum::<f64>().sqrt() / 2.0;
    assert!((area - 3.0_f64.sqrt() / 2.0).abs() < 1.0e-12);
}

#[test]
fn point_and_empty_slices_have_no_triangles() {
    let volume = cube();
    let point = slice_plane(&volume, [1.0; 3], 0.0).unwrap();
    assert_eq!(point.vertices, vec![[0.0; 3]]);
    assert!(point.triangles.is_empty());
    let empty = slice_plane(&volume, [1.0; 3], -1.0).unwrap();
    assert!(empty.vertices.is_empty());
    assert!(empty.triangles.is_empty());
}

#[test]
fn coplanar_face_and_tangent_edge_keep_their_dimensions() {
    let volume = cube();
    let face = slice_plane(&volume, [0.0, 0.0, 1.0], 0.0).unwrap();
    assert_eq!(face.vertices.len(), 4);
    assert!(face.vertices.iter().all(|point| point[2] == 0.0));
    assert_eq!(face.triangles.len(), 2);

    let edge = slice_plane(&volume, [1.0, 1.0, 0.0], 0.0).unwrap();
    assert_eq!(edge.vertices, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    assert!(edge.triangles.is_empty());
}

#[test]
fn scaling_plane_coefficients_preserves_the_slice() {
    let volume = cube();
    assert_eq!(
        slice_plane(&volume, [1.0; 3], 1.0),
        slice_plane(&volume, [8.0; 3], 8.0)
    );
}

#[test]
fn shallow_tangent_and_nearby_disjoint_plane_keep_their_dimensions() {
    let volume = cube();
    let tangent = slice_plane(&volume, [1.0, 5.0e-13, 5.0e-13], 0.0).unwrap();
    assert_eq!(tangent.vertices, vec![[0.0; 3]]);
    assert!(tangent.triangles.is_empty());

    let disjoint = slice_plane(&volume, [1.0, 0.0, 0.0], -5.0e-13).unwrap();
    assert!(disjoint.vertices.is_empty());
    assert!(disjoint.triangles.is_empty());
}

#[test]
fn wide_slice_keeps_all_corners_when_area_overflows() {
    let mut volume = cube();
    for vertex in &mut volume.vertices {
        *vertex = vertex.map(|coordinate| coordinate * 2.0e160);
    }
    let section = slice_plane(&volume, [1.0, 0.0, 0.0], 1.0e160).unwrap();
    assert_eq!(section.vertices.len(), 4);
    assert!(section.vertices.iter().all(|point| point[0] == 1.0e160));
    assert_eq!(section.triangles.len(), 2);
}

#[test]
fn narrow_slice_keeps_distinct_corners() {
    let section = slice_plane(&cube(), [1.0; 3], 5.0e-13).unwrap();
    assert_eq!(section.vertices.len(), 3);
    assert_eq!(section.triangles.len(), 1);
}

#[test]
fn oblique_plane_preserves_exact_corner_contact() {
    let volume = cube();
    for (normal, offset) in [([1.0, 1.0, 3.0], 5.0), ([1.0, 6.0, 6.0], 13.0)] {
        let section = slice_plane(&volume, normal, offset).unwrap();
        assert_eq!(section.vertices, vec![[1.0; 3]]);
        assert!(section.triangles.is_empty());
    }
}

#[test]
fn crossing_large_endpoints_preserves_the_midpoint() {
    let mut volume = cube();
    for vertex in &mut volume.vertices {
        vertex[0] = (vertex[0] * 2.0 - 1.0) * 1.0e308;
    }
    for normal in [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]] {
        let section = slice_plane(&volume, normal, 0.0).unwrap();
        assert_eq!(section.vertices.len(), 4);
        assert!(section.vertices.iter().all(|point| point[0] == 0.0));
        assert_eq!(section.triangles.len(), 2);
    }
}
