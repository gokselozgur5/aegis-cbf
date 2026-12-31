use aegis_viz::{clip_halfspaces, ClipError, HalfSpace, VolumeKind, MAX_HALFSPACES};

const VERTEX_TOL: f64 = 1.0e-12;
const RESIDUAL_TOL: f64 = 1.0e-7;

fn unit_cube() -> [HalfSpace; 6] {
    [
        HalfSpace {
            normal: [1.0, 0.0, 0.0],
            offset: 1.0,
        },
        HalfSpace {
            normal: [-1.0, 0.0, 0.0],
            offset: 0.0,
        },
        HalfSpace {
            normal: [0.0, 1.0, 0.0],
            offset: 1.0,
        },
        HalfSpace {
            normal: [0.0, -1.0, 0.0],
            offset: 0.0,
        },
        HalfSpace {
            normal: [0.0, 0.0, 1.0],
            offset: 1.0,
        },
        HalfSpace {
            normal: [0.0, 0.0, -1.0],
            offset: 0.0,
        },
    ]
}

fn vertices_match(actual: &[[f64; 3]], expected: &[[f64; 3]]) {
    assert_eq!(actual.len(), expected.len());
    for (got, want) in actual.iter().zip(expected.iter()) {
        for axis in 0..3 {
            assert!((got[axis] - want[axis]).abs() <= VERTEX_TOL);
        }
    }
}

fn independent_residuals(vertices: &[[f64; 3]], rows: &[HalfSpace]) {
    for vertex in vertices {
        for row in rows {
            let residual =
                row.normal[0] * vertex[0] + row.normal[1] * vertex[1] + row.normal[2] * vertex[2]
                    - row.offset;
            assert!(residual <= RESIDUAL_TOL);
        }
    }
}

fn same_vertex(left: [f64; 3], right: [f64; 3]) -> bool {
    (0..3).all(|axis| (left[axis] - right[axis]).abs() <= VERTEX_TOL)
}

#[test]
fn a_long_volume_with_a_slanted_face_is_bounded() {
    let rows = [
        ([-1.0, 0.0, 0.0], 0.0),
        ([0.0, -1.0, 0.0], 0.0),
        ([1e-11, 1.0, 0.0], 1.0),
        ([0.0, 0.0, -1.0], 0.0),
        ([0.0, 0.0, 1.0], 1.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 6);
    assert_eq!(clipped.faces.len(), 5);
}

#[test]
fn a_thin_box_far_along_another_axis_keeps_both_faces() {
    let rows = [
        ([1.0, 0.0, 0.0], 1e7 + 1.0),
        ([-1.0, 0.0, 0.0], -1e7),
        ([0.0, 1.0, 0.0], 1.0),
        ([0.0, -1.0, 0.0], 0.0),
        ([0.0, 0.0, 1.0], 1e-6),
        ([0.0, 0.0, -1.0], 0.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 8);
    assert_eq!(clipped.faces.len(), 6);
}

#[test]
fn unit_cube_matches_known_vertices_and_inequalities() {
    let cube = unit_cube();
    let cube_volume = clip_halfspaces(&cube).unwrap();
    assert_eq!(cube_volume.kind, VolumeKind::Bounded);
    vertices_match(
        &cube_volume.vertices,
        &[
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
    );
    independent_residuals(&cube_volume.vertices, &cube);
    assert_eq!(cube_volume.faces.len(), 6);
}

#[test]
fn acceptance_clipped_box_matches_known_vertices_and_inequalities() {
    let cube = unit_cube();
    let mut prism_rows = cube.to_vec();
    prism_rows.push(HalfSpace {
        normal: [1.0, 1.0, 0.0],
        offset: 1.0,
    });
    let before = prism_rows.clone();
    let prism = clip_halfspaces(&prism_rows).unwrap();
    assert_eq!(prism_rows, before);
    assert_eq!(prism.kind, VolumeKind::Bounded);
    vertices_match(
        &prism.vertices,
        &[
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
        ],
    );
    assert!(!prism
        .vertices
        .iter()
        .any(|vertex| same_vertex(*vertex, [1.0, 1.0, 0.0])));
    assert!(!prism
        .vertices
        .iter()
        .any(|vertex| same_vertex(*vertex, [1.0, 1.0, 1.0])));
    independent_residuals(&prism.vertices, &prism_rows);
    assert!(!prism.faces.is_empty());
    assert_eq!(prism.halfspaces, prism_rows);

    let mut axis_rows = cube.to_vec();
    axis_rows.push(HalfSpace {
        normal: [1.0, 0.0, 0.0],
        offset: 0.5,
    });
    let axis = clip_halfspaces(&axis_rows).unwrap();
    assert_eq!(axis.kind, VolumeKind::Bounded);
    vertices_match(
        &axis.vertices,
        &[
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
            [0.5, 0.0, 0.0],
            [0.5, 0.0, 1.0],
            [0.5, 1.0, 0.0],
            [0.5, 1.0, 1.0],
        ],
    );
    independent_residuals(&axis.vertices, &axis_rows);
}

#[test]
fn acceptance_empty_degenerate_and_unbounded_emit_no_faces() {
    let cube = unit_cube();

    let mut empty_axis = cube.to_vec();
    empty_axis.push(HalfSpace {
        normal: [1.0, 0.0, 0.0],
        offset: -0.5,
    });
    let empty_axis_volume = clip_halfspaces(&empty_axis).unwrap();
    assert_eq!(empty_axis_volume.kind, VolumeKind::Empty);
    assert!(empty_axis_volume.vertices.is_empty());
    assert!(empty_axis_volume.faces.is_empty());

    let mut empty_oblique = cube.to_vec();
    empty_oblique.push(HalfSpace {
        normal: [1.0, 1.0, 0.0],
        offset: -0.5,
    });
    let empty_oblique_volume = clip_halfspaces(&empty_oblique).unwrap();
    assert_eq!(empty_oblique_volume.kind, VolumeKind::Empty);
    assert!(empty_oblique_volume.vertices.is_empty());
    assert!(empty_oblique_volume.faces.is_empty());

    let conflict = [
        HalfSpace {
            normal: [1.0, 0.0, 0.0],
            offset: -2.0,
        },
        HalfSpace {
            normal: [-1.0, 0.0, 0.0],
            offset: -2.0,
        },
    ];
    let conflict_volume = clip_halfspaces(&conflict).unwrap();
    assert_eq!(conflict_volume.kind, VolumeKind::Empty);
    assert!(conflict_volume.vertices.is_empty());
    assert!(conflict_volume.faces.is_empty());

    let tiny_conflict = [
        HalfSpace {
            normal: [1.0e-12, 0.0, 0.0],
            offset: -1.0,
        },
        HalfSpace {
            normal: [-1.0e-12, 0.0, 0.0],
            offset: -1.0,
        },
    ];
    let tiny_conflict_volume = clip_halfspaces(&tiny_conflict).unwrap();
    assert_eq!(tiny_conflict_volume.kind, VolumeKind::Empty);
    assert!(tiny_conflict_volume.vertices.is_empty());
    assert!(tiny_conflict_volume.faces.is_empty());

    let mut degenerate_rows = cube.to_vec();
    degenerate_rows.push(HalfSpace {
        normal: [1.0, 0.0, 0.0],
        offset: 0.0,
    });
    degenerate_rows.push(HalfSpace {
        normal: [-1.0, 0.0, 0.0],
        offset: 0.0,
    });
    let degenerate = clip_halfspaces(&degenerate_rows).unwrap();
    assert_eq!(degenerate.kind, VolumeKind::Degenerate);
    vertices_match(
        &degenerate.vertices,
        &[
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
        ],
    );
    assert!(degenerate.faces.is_empty());

    let octant = [
        HalfSpace {
            normal: [-1.0, 0.0, 0.0],
            offset: 0.0,
        },
        HalfSpace {
            normal: [0.0, -1.0, 0.0],
            offset: 0.0,
        },
        HalfSpace {
            normal: [0.0, 0.0, -1.0],
            offset: 0.0,
        },
    ];
    let octant_volume = clip_halfspaces(&octant).unwrap();
    assert_eq!(octant_volume.kind, VolumeKind::Unbounded);
    assert!(octant_volume.vertices.is_empty());
    assert!(octant_volume.faces.is_empty());

    let empty_input = clip_halfspaces(&[]).unwrap();
    assert_eq!(empty_input.kind, VolumeKind::Unbounded);
    assert!(empty_input.vertices.is_empty());
    assert!(empty_input.faces.is_empty());
}

#[test]
fn guard_errors_and_redundant_rows() {
    let nan_row = [HalfSpace {
        normal: [1.0, 0.0, 0.0],
        offset: f64::NAN,
    }];
    assert_eq!(clip_halfspaces(&nan_row), Err(ClipError::NonFiniteInput));

    let zero_normal = [HalfSpace {
        normal: [0.0, 0.0, 0.0],
        offset: 1.0,
    }];
    assert_eq!(clip_halfspaces(&zero_normal), Err(ClipError::ZeroNormal));

    let signed_zero = [HalfSpace {
        normal: [-0.0, 0.0, -0.0],
        offset: 1.0,
    }];
    assert_eq!(clip_halfspaces(&signed_zero), Err(ClipError::ZeroNormal));

    let mixed = [HalfSpace {
        normal: [0.0, f64::INFINITY, 0.0],
        offset: 1.0,
    }];
    assert_eq!(clip_halfspaces(&mixed), Err(ClipError::NonFiniteInput));

    let overflow = vec![
        HalfSpace {
            normal: [1.0, 0.0, 0.0],
            offset: 1.0,
        };
        MAX_HALFSPACES + 1
    ];
    assert_eq!(clip_halfspaces(&overflow), Err(ClipError::CapacityExceeded));

    let mut redundant = unit_cube().to_vec();
    redundant.push(HalfSpace {
        normal: [1.0, 0.0, 0.0],
        offset: 1.0,
    });
    let volume = clip_halfspaces(&redundant).unwrap();
    assert_eq!(volume.kind, VolumeKind::Bounded);
    assert_eq!(volume.vertices.len(), 8);
}

fn centered_cube(scale: f64) -> Vec<HalfSpace> {
    let mut rows = Vec::new();
    for axis in 0..3 {
        for sign in [1.0, -1.0] {
            let mut normal = [0.0; 3];
            normal[axis] = sign * scale;
            rows.push(HalfSpace {
                normal,
                offset: scale,
            });
        }
    }
    rows
}

#[test]
fn row_magnitude_does_not_change_the_volume() {
    let mut rows = centered_cube(1.0);
    rows.push(HalfSpace {
        normal: [1.0e-10, 0.0, 0.0],
        offset: 5.0e-11,
    });
    let clipped = clip_halfspaces(&rows).unwrap();
    let largest_x = clipped
        .vertices
        .iter()
        .fold(f64::NEG_INFINITY, |max, vertex| max.max(vertex[0]));
    assert!((largest_x - 0.5).abs() <= VERTEX_TOL, "x = {largest_x}");
    assert_eq!(clipped.halfspaces, rows);

    for scale in [1.0e-15, 1.0e-11] {
        let rows = centered_cube(scale);
        let cube = clip_halfspaces(&rows).unwrap();
        assert_eq!(cube.kind, VolumeKind::Bounded, "scale {scale:e}");
        assert_eq!(cube.vertices.len(), 8);
        assert_eq!(cube.faces.len(), 6);
        assert!(cube.faces.iter().all(|face| face.vertex_indices.len() == 4));
        assert_eq!(cube.halfspaces, rows);
    }
}

fn unit_offset(normals: [[f64; 3]; 4]) -> Vec<HalfSpace> {
    normals
        .map(|normal| HalfSpace {
            normal,
            offset: 1.0,
        })
        .to_vec()
}

#[test]
fn nearly_parallel_rows_keep_the_basis_orthogonal() {
    let mut rows = unit_offset([
        [1.0, 1.0, 1.0],
        [1.0, 1.0, 1.0001],
        [1.0, 1.0001, 1.0],
        [0.0, 0.0, 1.0],
    ]);
    assert_eq!(clip_halfspaces(&rows).unwrap().kind, VolumeKind::Unbounded);
    rows.extend(unit_cube());
    let cut = clip_halfspaces(&rows).unwrap();
    assert_eq!(cut.kind, VolumeKind::Bounded);
    assert_eq!((cut.vertices.len(), cut.faces.len()), (5, 5));

    let flat = unit_offset([
        [1.0, 1.0, 0.0],
        [1.0, 1.0001, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 3.0, 0.0],
    ]);
    assert_eq!(clip_halfspaces(&flat).unwrap().kind, VolumeKind::Unbounded);
}

#[test]
fn corners_are_listed_once_at_large_coordinates() {
    for size in [1.0, 10_000.0, 30_000.0, 100_000.0, 1_000_000.0] {
        for normal in [[0.0, 1.0, 2.0], [0.0, 1.0, 3.0]] {
            let mut rows = unit_cube().to_vec();
            for row in &mut rows {
                row.offset *= size;
            }
            rows.push(HalfSpace {
                normal,
                offset: size,
            });
            let cut = clip_halfspaces(&rows).unwrap();
            assert_eq!(cut.kind, VolumeKind::Bounded, "size {size} {normal:?}");
            let counts = (cut.vertices.len(), cut.faces.len());
            assert_eq!(counts, (6, 5), "size {size} {normal:?}");
        }
    }
}

#[test]
fn a_far_vertex_does_not_make_the_volume_empty() {
    let rows = [
        HalfSpace {
            normal: [1.0, 1.0, 1.0],
            offset: 1.0,
        },
        HalfSpace {
            normal: [1.0, 1.0000001, 1.0],
            offset: 2.0,
        },
        HalfSpace {
            normal: [1.0, 2.0, 0.0],
            offset: 1.0,
        },
    ];
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Unbounded);
}

// The six axis rows of the box spanning low to high.
fn box_rows(low: [f64; 3], high: [f64; 3]) -> Vec<HalfSpace> {
    let mut rows = Vec::new();
    for axis in 0..3 {
        for (sign, offset) in [(1.0, high[axis]), (-1.0, -low[axis])] {
            let mut normal = [0.0; 3];
            normal[axis] = sign;
            rows.push(HalfSpace { normal, offset });
        }
    }
    rows
}

#[test]
fn a_thin_box_far_from_the_origin_keeps_its_corners() {
    let cases = [
        ([1.0e12 - 1.0, -0.4, -0.4], [1.0e12 + 1.0, 0.4, 0.4]),
        ([1.0e6, -1.0, -1.0], [1.0e6 + 5.0e-7, 1.0, 1.0]),
    ];
    for (low, high) in cases {
        let clipped = clip_halfspaces(&box_rows(low, high)).unwrap();
        assert_eq!(clipped.kind, VolumeKind::Bounded, "low {low:?}");
        let counts = (clipped.vertices.len(), clipped.faces.len());
        assert_eq!(counts, (8, 6), "low {low:?}");
    }
}

#[test]
fn a_slanted_plane_through_a_large_cube_is_a_face() {
    let size = 1.0e8;
    let mut rows = box_rows([-size; 3], [size; 3]);
    rows.push(HalfSpace {
        normal: [0.0, 1.0, 3.0],
        offset: size,
    });
    let cut = clip_halfspaces(&rows).unwrap();
    assert_eq!(cut.kind, VolumeKind::Bounded);
    assert_eq!((cut.vertices.len(), cut.faces.len()), (8, 6));
}

#[test]
fn a_flat_cut_through_a_large_cube_is_degenerate() {
    let s = 1.0e10;
    let mut rows = box_rows([-s; 3], [s; 3]);
    rows.push(HalfSpace {
        normal: [1.0, 1.0, 1.0],
        offset: s / 3.0,
    });
    rows.push(HalfSpace {
        normal: [-1.0, -1.0, -1.0],
        offset: -s / 3.0,
    });
    let flat = clip_halfspaces(&rows).unwrap();
    assert_eq!(flat.kind, VolumeKind::Degenerate);
    assert!(flat.faces.is_empty());
}

#[test]
fn a_corner_shared_by_four_slanted_planes_is_listed_once() {
    let rows = [
        ([1.0, 0.0, 0.0], 1000.0),
        ([0.0, 0.0, -1.0], 1000.0),
        ([-1.0, -1.0, 2.0], -514.0),
        ([-3.0, 3.0, 2.0], -2948.0),
        ([0.0, 2.0, -2.0], -228.0),
        ([-3.0, 1.0, 3.0], -2359.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let cut = clip_halfspaces(&rows).unwrap();
    assert_eq!(cut.kind, VolumeKind::Bounded);
    assert_eq!((cut.vertices.len(), cut.faces.len()), (6, 5));
}

#[test]
fn a_corner_shared_by_slanted_planes_near_the_origin_is_listed_once() {
    let mut rows = box_rows([-10.0; 3], [10.0; 3]);
    rows.extend(
        [
            ([-1.0, -6.0, -1.0], 37.0),
            ([-9.0, -8.0, 1.0], 83.0),
            ([-9.0, -6.0, -2.0], 79.0),
            ([2.0, -4.0, -7.0], 24.0),
            ([-8.0, 7.0, 0.0], 5.0),
        ]
        .map(|(normal, offset)| HalfSpace { normal, offset }),
    );
    let cut = clip_halfspaces(&rows).unwrap();
    assert_eq!(cut.kind, VolumeKind::Bounded);
    assert_eq!((cut.vertices.len(), cut.faces.len()), (9, 7));
}

#[test]
fn slanted_corners_at_large_coordinates_keep_faces_and_flatness() {
    let cases = [
        (
            box_rows([-1.0e7; 3], [1.0e7; 3]),
            vec![
                ([3.0, -1.0, 3.0], -4.4e7),
                ([-2.0, 1.0, -2.0], 3.2e7),
                ([-2.0, 3.0, -1.0], 4.4e7),
                ([-2.0, 3.0, -3.0], 5.2e7),
                ([-2.0, 1.0, -1.0], 2.8e7),
                ([1.0, 0.0, -3.0], 4.0e6),
            ],
            (VolumeKind::Bounded, 5, 5),
        ),
        (
            box_rows(
                [609189.0, -282858.0, -19659.0],
                [609209.0, -282838.0, -19639.0],
            ),
            vec![
                ([0.0, -2.0, 1.0], 546056.0),
                ([3.0, -3.0, -1.0], 2695793.0),
                ([-1.0, -2.0, 2.0], -82788.0),
                ([-1.0, 0.0, -2.0], -569906.0),
                ([1.0, 0.0, 2.0], 569906.0),
            ],
            (VolumeKind::Degenerate, 5, 0),
        ),
    ];
    for (mut rows, slanted, expected) in cases {
        rows.extend(
            slanted
                .into_iter()
                .map(|(normal, offset)| HalfSpace { normal, offset }),
        );
        let cut = clip_halfspaces(&rows).unwrap();
        let found = (cut.kind, cut.vertices.len(), cut.faces.len());
        assert_eq!(found, expected);
    }
}

#[test]
fn contradictory_rows_stay_empty_when_a_corner_overflows() {
    let cases = [
        [
            ([1.0, -3.0, 2.0], -1.0e300),
            ([-1.0, 3.0, -2.0], -1.0e300),
            ([1.0, -2.99999999, 2.00000001], 2.0e300),
            ([1.00000001, -2.99999999, 2.0], -1.0e300),
        ],
        [
            ([2.0, -3.0, 4.0], -1.0e300),
            ([-2.0, 3.0, -4.0], -1.0e300),
            ([-2.0, 3.0, -3.99999999], 0.0),
            ([1.99999999, -3.0, 4.0], 2.0e300),
        ],
    ];
    for case in cases {
        let rows = case.map(|(normal, offset)| HalfSpace { normal, offset });
        let clipped = clip_halfspaces(&rows).unwrap();
        assert_eq!(clipped.kind, VolumeKind::Empty);
        assert!(clipped.vertices.is_empty());
    }
}

#[test]
fn a_far_point_does_not_hide_contradictory_rows() {
    let mut rows = [
        ([1.0, 0.0, 0.0], 0.0),
        ([-1.0, 0.0, 0.0], -1.0),
        ([0.0, 1.0, 0.0], 0.0),
        ([0.0, 1.0, 1.0e-9], 1.0e6),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset })
    .to_vec();
    let far = [
        ([0.0, -1.0, 0.0], 0.0),
        ([0.0, 0.0, -1.0], 0.0),
        ([0.0, 0.0, 1.0], 1.0e16),
    ];
    for extra in [&far[..0], &far[..]] {
        rows.extend(
            extra
                .iter()
                .map(|&(normal, offset)| HalfSpace { normal, offset }),
        );
        let clipped = clip_halfspaces(&rows).unwrap();
        assert_eq!(clipped.kind, VolumeKind::Empty, "rows {}", rows.len());
        assert!(clipped.vertices.is_empty());
    }
}

#[test]
fn a_prism_with_a_far_corner_is_not_empty() {
    let open = [([1.0, 1.0, 0.0], 1.0e7), ([1.0, 3.0, 0.0], -3.0e7)]
        .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&open).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Unbounded);

    let closed = [
        ([1.0, 0.0, 0.0], 0.0),
        ([-1.0, 0.0, 0.0], -1.0),
        ([1.0, 1.0e-11, 0.0], 1.0e6),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&closed).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Empty);
}

#[test]
fn a_corner_with_one_large_coordinate_is_not_empty() {
    let sets = [
        [
            ([1.0, 0.0, -2.0], 755.0),
            ([0.0, 0.0, -4.0], 313.0),
            ([4.0, 1.0, 0.0], 67797096529.0),
        ],
        [
            ([-3.0, -2.0, -2.0], 45635033.0),
            ([0.0, 0.0, -1.0], 561.0),
            ([2.0, 0.0, 4.0], 451.0),
        ],
        [
            ([2.0, 0.0, 4.0], 22.0),
            ([2.0, 0.0, 3.0], 17.0),
            ([-4.0, -2.0, -1.0], 38734198427.0),
        ],
    ];
    for set in sets {
        let rows = set.map(|(normal, offset)| HalfSpace { normal, offset });
        let clipped = clip_halfspaces(&rows).unwrap();
        assert_eq!(clipped.kind, VolumeKind::Unbounded, "{rows:?}");
    }
}

#[test]
fn dependent_rows_do_not_give_a_corner() {
    let rows = [
        ([751.0, -925.0, -848.0], 3499907.0),
        ([-679.0, 457.0, 889.0], 23936733.0),
        ([916.0, -794.0, 353.0], 17030510.0),
        ([-326.0, -168.0, 66.0], 27267572.0),
        ([3.0, -2.0, 3.0], 6.0),
        ([-3.0, 2.0, -3.0], -7.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Empty);
    assert!(clipped.vertices.is_empty());
}

#[test]
fn a_corner_of_nearly_opposite_coplanar_rows_is_not_empty() {
    let rows = [
        ([100000.0, 0.0, 0.0], -99694.0),
        ([-200000.0, 400000.0, 0.0], -254775000000.0),
        ([200002.0, -399998.0, 0.0], 254773726122.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Unbounded);
}

#[test]
fn a_corner_of_almost_dependent_planes_is_listed_once() {
    let rows = [
        ([1.0, 0.0, 0.0], -2.0),
        ([-1.0, 0.0, 0.0], 4.0),
        ([0.0, 1.0, 0.0], -1.0),
        ([0.0, -1.0, 0.0], 3.0),
        ([0.0, 0.0, 1.0], -5.0),
        ([0.0, 0.0, -1.0], 7.0),
        ([117.0, 1.0, 1.0], -240.0),
        ([246.0, 255.0, 253.0], -2012.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 8);
}

#[test]
fn nearly_parallel_independent_rows_are_not_empty() {
    let rows = [
        ([10000000.0, 10000000.0, 10000000.0], 0.0),
        ([10000000.0, 10000000.0, 10000001.0], 0.0),
        ([10000000.0, 10000001.0, 10000000.0], 0.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Unbounded);
}

#[test]
fn the_corner_of_nearly_parallel_rows_is_listed() {
    let rows = [
        ([10000000.0, 10000000.0, 10000000.0], 60000000.0),
        ([10000000.0, 10000000.0, 10000001.0], 60000003.0),
        ([10000000.0, 10000001.0, 10000000.0], 60000002.0),
        ([-1.0, 0.0, 0.0], 4.0),
        ([0.0, -1.0, 0.0], 3.0),
        ([0.0, 0.0, -1.0], 2.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 8);
}

#[test]
fn far_coplanar_rows_with_a_common_point_are_not_empty() {
    let rows = [
        ([6913877.0, -7584243.0, 0.0], 1705020000000.0),
        ([-6913879.0, 7584245.0, 0.0], -1705100000000.0),
        ([6913878.0, -7584245.0, 0.0], 1704650000000.0),
        ([-6913877.0, 7584247.0, 0.0], -1703380000000.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Unbounded);
}

#[test]
fn a_corner_with_a_large_rounding_error_is_listed_once() {
    let rows = [
        ([-1.0, 0.0, 0.0], 44.0),
        ([0.0, -1.0, 0.0], -27.0),
        ([0.0, 0.0, -1.0], -34.0),
        ([744.0, 857.0, 2.0], -6323.0),
        ([742.0, 859.0, 2.0], -6181.0),
        ([746.0, 861.0, 1.0], -6327.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 7);
}

#[test]
fn dependent_normals_with_a_nearly_parallel_pair_are_not_empty() {
    let rows = [
        ([300000.0, 0.0, 100000.0], 800372.0),
        ([300000.0, 2.0, 99998.0], 800000.0),
        ([300000.0, 100000.0, 0.0], 800510.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Unbounded);
}

#[test]
fn dependent_normals_that_elimination_still_solves_are_not_empty() {
    let rows = [
        ([299999.0, 300000.0, -1.0], 1200096.0),
        ([300001.0, 300002.0, -4.0], 1200098.0),
        ([-1.0, 0.0, 449999.0], 900096.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Unbounded);
}

#[test]
fn a_corner_with_a_rounding_error_above_the_merge_cap_is_listed_once() {
    let rows = [
        ([-1.0, 0.0, 0.0], -43.0),
        ([0.0, -1.0, 0.0], 35.0),
        ([0.0, 0.0, -1.0], 20.0),
        ([9124.0, 12101.0, 2.0], -27625.0),
        ([9123.0, 12104.0, 2.0], -27773.0),
        ([9124.0, 12102.0, 2.0], -27660.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 5);
}

#[test]
fn corners_of_a_thin_slab_with_nearly_parallel_planes_stay_distinct() {
    let rows = [
        ([44053.0, 32613.0, 1.0], 1076758.0),
        ([44054.0, 32609.0, 3.0], 1076794.0),
        ([44054.0, 32612.0, 1.0], 1076772.0),
        ([-1.0, 0.0, 0.0], -17.0),
        ([0.0, -1.0, 0.0], -6.0),
        ([0.0, 0.0, -10000.0], -199999.0),
        ([0.0, 0.0, 10000.0], 200004.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 9);
}

#[test]
fn a_point_outside_a_nearly_parallel_plane_is_not_a_corner() {
    let rows = [
        ([39876.0, 27200.0, 2.0], -1463004.0),
        ([39883.0, 27199.0, 1.0], -1463124.0),
        ([39878.0, 27203.0, 3.0], -1463119.0),
        ([-1.0, 0.0, 0.0], 22.0),
        ([0.0, -1.0, 0.0], 25.0),
        ([0.0, 0.0, -10000.0], 40001.0),
        ([0.0, 0.0, 10000.0], -39996.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 10);
}

#[test]
fn a_corner_with_a_zero_coordinate_is_kept() {
    let rows = [
        ([-1.0, 0.0, 0.0], 12.0),
        ([0.0, 0.0, -1.0], 12.0),
        ([5.0, 0.0, 0.0], 0.0),
        ([7.0, -5.0, -3.0], -21.0),
        ([9.0, 2.0, 5.0], 35.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 6);
}

#[test]
fn a_thin_box_very_far_along_another_axis_is_bounded() {
    let rows = box_rows([0.0, 1e9, 0.0], [20.0, 1e9 + 20.0, 1e-6]);
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 8);
    assert_eq!(clipped.faces.len(), 6);
    for face in &clipped.faces {
        assert_eq!(face.vertex_indices.len(), 4);
    }
}

#[test]
fn a_box_thin_far_from_the_origin_keeps_all_eight_corners() {
    let rows = box_rows([1e8, 0.0, 0.0], [1e8 + 1.0 / 32768.0, 1.0, 1.0]);
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 8);
    assert_eq!(clipped.faces.len(), 6);
}

#[test]
fn a_tiny_normal_component_does_not_hide_a_corner() {
    let rows = [
        ([-1.0, 0.0, 0.0], 0.0),
        ([1.0, 0.0, 1e-15], 1.0),
        ([0.0, -1.0, 0.0], 0.0),
        ([0.0, 1.0, 0.0], 1.0),
        ([0.0, 0.0, -1.0], 0.0),
    ]
    .map(|(normal, offset)| HalfSpace { normal, offset });
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 6);
    let mut sizes: Vec<usize> = clipped
        .faces
        .iter()
        .map(|face| face.vertex_indices.len())
        .collect();
    sizes.sort_unstable();
    assert_eq!(sizes, [3, 3, 4, 4, 4]);
}

#[test]
fn a_flat_sheet_through_a_large_box_is_degenerate() {
    let mut rows = box_rows([0.0, 0.0, 0.0], [1e7, 1e7, 1e6]);
    for (normal, offset) in [([-2.0, 2.0, 1.0], 3.0), ([2.0, -2.0, -1.0], -3.0)] {
        rows.push(HalfSpace { normal, offset });
    }
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Degenerate);
    assert_eq!(clipped.vertices.len(), 6);
    assert!(clipped.faces.is_empty());
}

#[test]
fn a_slab_with_a_huge_extent_is_bounded_and_a_huge_sheet_is_flat() {
    let rows = box_rows([0.0; 3], [1e24, 1e24, 1.0]);
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 8);
    assert_eq!(clipped.faces.len(), 6);
    assert!(clipped.faces.iter().all(|f| f.vertex_indices.len() == 4));
    let rows = box_rows([0.0; 3], [1e200, 1e200, 0.0]);
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Degenerate);
    assert_eq!(clipped.vertices.len(), 4);
    assert!(clipped.faces.is_empty());
}

#[test]
fn a_corner_near_a_far_face_is_not_listed_on_it() {
    let low = [-1e8, 1e-6, 1e9];
    let mut rows = box_rows(low, [-99999999.999, 100000000.000001, 1000000000.001]);
    for (normal, offset) in [
        ([-0.21987613259580208, 0.0, 1.0], 1021987613.2602077),
        (
            [
                0.18061329495036693,
                -3.850586022690327e-12,
                0.27043350832660185,
            ],
            252372178.83173054,
        ),
    ] {
        rows.push(HalfSpace { normal, offset });
    }
    let clipped = clip_halfspaces(&rows).unwrap();
    assert_eq!(clipped.kind, VolumeKind::Bounded);
    assert_eq!(clipped.vertices.len(), 10);
    let face = clipped.faces.iter().find(|f| f.halfspace_index == 6);
    assert_eq!(face.unwrap().vertex_indices.len(), 4);
}
