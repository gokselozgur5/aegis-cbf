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
