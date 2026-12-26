use aegis_geom::{Face, Polytope, PolytopeError};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
    }
}

fn tetrahedron() -> [ColVec<3>; 4] {
    [
        vec3(1.0, 1.0, 1.0),
        vec3(1.0, -1.0, -1.0),
        vec3(-1.0, 1.0, -1.0),
        vec3(-1.0, -1.0, 1.0),
    ]
}

/// Every directed edge has one reverse, and every other vertex lies behind each face.
fn assert_closed_and_outward<const V: usize, const F: usize>(body: &Polytope<V, F>) {
    let edges = || {
        body.faces().iter().flat_map(|face| {
            let [a, b, c] = face.vertices;
            [(a, b), (b, c), (c, a)]
        })
    };
    for (a, b) in edges() {
        assert_eq!(edges().filter(|&edge| edge == (a, b)).count(), 1);
        assert_eq!(edges().filter(|&edge| edge == (b, a)).count(), 1);
    }
    for face in body.faces() {
        let base = body.vertices()[face.vertices[0]];
        for (index, vertex) in body.vertices().iter().enumerate() {
            let height: f64 = (0..3)
                .map(|axis| face.normal.data[axis][0] * (vertex.data[axis][0] - base.data[axis][0]))
                .sum();
            assert!(face.vertices.contains(&index) || height < 0.0);
        }
    }
}

#[test]
fn tetrahedron_is_closed_and_outward_in_either_order() {
    let [a, b, c, d] = tetrahedron();
    for points in [[a, b, c, d], [b, a, c, d]] {
        let body = Polytope::<4, 4>::from_tetrahedron(points).unwrap();
        assert_eq!(body.faces().len(), 4);
        assert_closed_and_outward(&body);
    }
}

#[test]
fn face_has_unit_normal_and_refuses_collinear_points() {
    let (a, b) = (vec3(0.0, 0.0, 0.0), vec3(2.0, 0.0, 0.0));
    let face = Face::through(&a, &b, &vec3(0.0, 2.0, 0.0), [0, 1, 2]).unwrap();
    assert_eq!(face.normal, vec3(0.0, 0.0, 1.0));
    for third in [vec3(4.0, 0.0, 0.0), a] {
        let refused = Face::through(&a, &b, &third, [0, 1, 2]);
        assert_eq!(refused, Err(PolytopeError::DegenerateFace));
    }
}

#[test]
fn expansion_around_one_point_stays_closed_and_outward() {
    let mut body = Polytope::<5, 6>::from_tetrahedron(tetrahedron()).unwrap();
    body.expand(vec3(-1.0, -1.0, -1.0)).unwrap();
    assert_eq!((body.vertices().len(), body.faces().len()), (5, 6));
    assert_closed_and_outward(&body);
}

#[test]
fn expansion_buries_a_vertex_that_sees_three_faces() {
    let mut body = Polytope::<5, 6>::from_tetrahedron(tetrahedron()).unwrap();
    body.expand(vec3(2.0, 2.0, 2.0)).unwrap();
    assert_eq!((body.vertices().len(), body.faces().len()), (5, 4));
    assert_closed_and_outward(&body);
}

/// A refused expansion must report `error` and leave the body untouched.
fn assert_refused<const V: usize, const F: usize>(
    points: [ColVec<3>; 4],
    point: ColVec<3>,
    error: PolytopeError,
) {
    let mut body = Polytope::<V, F>::from_tetrahedron(points).unwrap();
    let before = body;
    assert_eq!(body.expand(point), Err(error));
    assert_eq!(body, before);
}

#[test]
fn refused_expansion_leaves_the_polytope_unchanged() {
    let (start, outside) = (tetrahedron(), vec3(-1.0, -1.0, -1.0));
    assert_refused::<4, 8>(start, outside, PolytopeError::VertexCapacity);
    assert_refused::<5, 4>(start, outside, PolytopeError::FaceCapacity);
    assert_refused::<5, 6>(start, vec3(0.0, 0.0, 0.0), PolytopeError::PointNotOutside);
    let nan = vec3(f64::NAN, 0.0, 0.0);
    assert_refused::<5, 6>(start, nan, PolytopeError::NonFiniteInput);

    // Barely above one face and almost in line with one of its edges.
    let corner = [
        vec3(0.0, 0.0, 0.0),
        vec3(1.0, 0.0, 0.0),
        vec3(0.0, 1.0, 0.0),
        vec3(0.0, 0.0, 1.0),
    ];
    let sliver = vec3(-1.0, 0.0, -1.5e-12);
    assert_refused::<5, 6>(corner, sliver, PolytopeError::DegenerateFace);
}

#[test]
fn tetrahedron_refuses_flat_input_and_small_capacity() {
    let [a, b, c, _] = tetrahedron();
    let flat = Polytope::<4, 4>::from_tetrahedron([a, b, c, a]);
    assert_eq!(flat, Err(PolytopeError::DegenerateFace));
    let few_vertices = Polytope::<3, 4>::from_tetrahedron(tetrahedron());
    assert_eq!(few_vertices, Err(PolytopeError::VertexCapacity));
    let few_faces = Polytope::<4, 3>::from_tetrahedron(tetrahedron());
    assert_eq!(few_faces, Err(PolytopeError::FaceCapacity));
}

/// Closed edges, face corners on their plane and no vertex above it, within rounding.
fn assert_bounds<const V: usize, const F: usize>(body: &Polytope<V, F>) {
    let edges = || {
        body.faces().iter().flat_map(|face| {
            let [a, b, c] = face.vertices;
            [(a, b), (b, c), (c, a)]
        })
    };
    for (a, b) in edges() {
        assert_eq!(edges().filter(|&edge| edge == (a, b)).count(), 1);
        assert_eq!(edges().filter(|&edge| edge == (b, a)).count(), 1);
    }
    for face in body.faces() {
        let base = body.vertices()[face.vertices[0]];
        for (index, vertex) in body.vertices().iter().enumerate() {
            let offset = [0, 1, 2].map(|axis| vertex.data[axis][0] - base.data[axis][0]);
            let height: f64 = (0..3)
                .map(|axis| face.normal.data[axis][0] * offset[axis])
                .sum();
            let bound = 2e-12 * offset.iter().map(|value| value.abs()).sum::<f64>();
            assert!(height <= bound, "vertex {index} is {height} above a face");
            assert!(!face.vertices.contains(&index) || height >= -bound);
        }
    }
}

#[test]
fn point_within_rounding_of_a_hidden_face_keeps_the_surface_convex() {
    let corner = [
        vec3(0.0, 0.0, 0.0),
        vec3(1.0, 0.0, 0.0),
        vec3(0.0, 1.0, 0.0),
        vec3(0.0, 0.0, 1.0),
    ];
    let mut body = Polytope::<5, 6>::from_tetrahedron(corner).unwrap();
    let before = body;
    match body.expand(vec3(2.0, -1.5e-12, -2.5e-12)) {
        Ok(()) => assert_bounds(&body),
        Err(_) => assert_eq!(body, before),
    }
}

/// Lattice point in `{-1, 0, 1}` with offsets between `1e-15` and `1e-9`.
fn noisy_lattice_point(state: &mut u64) -> ColVec<3> {
    let mut draw = |range: u64| {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (*state >> 33) % range
    };
    let [x, y, z] = [(); 3].map(|()| {
        let base = draw(3) as f64 - 1.0;
        let scale = [0.0, 1e-15, 1e-14, 1e-13, 1e-12, 1e-11, 1e-10, 1e-9][draw(8) as usize];
        base + scale * (draw(11) as f64 - 5.0) / 2.0
    });
    vec3(x, y, z)
}

#[test]
fn noisy_lattice_expansions_stay_convex_or_change_nothing() {
    let (mut state, mut accepted, mut inconsistent) = (1, 0, 0);
    for _ in 0..2_000 {
        let start = [(); 4].map(|()| noisy_lattice_point(&mut state));
        let Ok(mut body) = Polytope::<12, 20>::from_tetrahedron(start) else {
            continue;
        };
        assert_bounds(&body);
        for _ in 0..8 {
            let before = body;
            match body.expand(noisy_lattice_point(&mut state)) {
                Ok(()) => accepted += 1,
                Err(error) => {
                    assert_eq!(body, before);
                    inconsistent += usize::from(error == PolytopeError::InconsistentSurface);
                }
            }
            assert_bounds(&body);
        }
    }
    assert!(accepted > 1_000 && inconsistent > 0);
    println!("accepted {accepted}, inconsistent {inconsistent}");
}

/// Face of the triangle with corners at the origin, `b` and `c`.
fn face_from_origin(b: ColVec<3>, c: ColVec<3>) -> Result<Face, PolytopeError> {
    Face::through(&vec3(0.0, 0.0, 0.0), &b, &c, [0, 1, 2])
}

/// Face of a 3-4-5 triangle whose exact unit normal is `(0.6, 0.8, 0)`.
fn scaled_triangle(s: f64) -> Result<Face, PolytopeError> {
    face_from_origin(vec3(0.0, 0.0, s), vec3(4.0 * s, -3.0 * s, 0.0))
}

fn assert_normal(face: Result<Face, PolytopeError>, expected: [f64; 3]) {
    for (value, expected) in face.unwrap().normal.data.iter().zip(expected) {
        assert!((value[0] - expected).abs() <= 4.0 * f64::EPSILON);
    }
}

#[test]
fn face_gives_a_unit_normal_to_small_and_large_triangles() {
    let s = 2f64.powi(-269);
    let halved = face_from_origin(vec3(1.5 * s, 0.0, 0.0), vec3(0.0, s, 0.0));
    assert_normal(halved, [0.0, 0.0, 1.0]);
    // At 2^-600 the unscaled cross product is exactly zero.
    // `powi` cannot reach the subnormal 2^-1070, so it is built from bits.
    assert_normal(scaled_triangle(f64::from_bits(1 << 4)), [0.6, 0.8, 0.0]);
    for exponent in [-600, -269, -257, -256, 254] {
        let face = scaled_triangle(2f64.powi(exponent));
        assert_normal(face, [0.6, 0.8, 0.0]);
    }
    let huge = scaled_triangle(2f64.powi(255));
    assert_eq!(huge, Err(PolytopeError::NonFiniteResult));
}

fn assert_unit(face: &Face) {
    let squared: f64 = face.normal.data.iter().map(|[value]| value * value).sum();
    assert!((squared - 1.0).abs() <= 16.0 * f64::EPSILON, "{squared}");
}

#[test]
fn small_faces_are_unit_or_refused() {
    for exponent in -275..=-250 {
        match scaled_triangle(2f64.powi(exponent)) {
            Ok(face) => assert_unit(&face),
            Err(error) => assert_eq!(error, PolytopeError::DegenerateFace),
        }
    }
    let s = 2f64.powi(-270);
    let points = tetrahedron().map(|p| Mat {
        data: p.data.map(|[value]| [value * s]),
    });
    match Polytope::<4, 4>::from_tetrahedron(points) {
        Ok(body) => body.faces().iter().for_each(assert_unit),
        Err(error) => assert_eq!(error, PolytopeError::DegenerateFace),
    }
}

#[test]
fn face_keeps_the_flatness_limit_when_a_squared_edge_underflows() {
    let sliver = face_from_origin(vec3(1e150, 0.0, 0.0), vec3(1e-170, 1e-185, 0.0));
    assert_eq!(sliver, Err(PolytopeError::DegenerateFace));
}

#[test]
fn face_flatness_does_not_depend_on_the_corner_order() {
    let (p0, p1) = (vec3(0.0, 0.0, 0.0), vec3(1.0, 0.0, 0.0));
    let orders = |p2| [[p0, p1, p2], [p1, p2, p0], [p2, p0, p1]];
    for [a, b, c] in orders(vec3(0.0, 1e-13, 0.0)) {
        let refused = Face::through(&a, &b, &c, [0, 1, 2]);
        assert_eq!(refused, Err(PolytopeError::DegenerateFace));
    }
    for [a, b, c] in orders(vec3(0.0, 1e-11, 0.0)) {
        let face = Face::through(&a, &b, &c, [0, 1, 2]).unwrap();
        assert_eq!(face.normal, vec3(0.0, 0.0, 1.0));
    }
}

/// `from_tetrahedron` accepts the four points in all 24 orders.
fn assert_every_order_accepted(points: [ColVec<3>; 4]) {
    for code in 0..256 {
        let order = [code % 4, code / 4 % 4, code / 16 % 4, code / 64];
        if (0..4).all(|index| order.contains(&index)) {
            let body = Polytope::<4, 4>::from_tetrahedron(order.map(|index| points[index]));
            assert!(body.is_ok(), "{order:?}: {body:?}");
        }
    }
}

#[test]
fn tetrahedron_flatness_does_not_depend_on_the_point_order() {
    let points = [
        vec3(0.0, 0.0, 0.0),
        vec3(1.0, 0.0, 0.0),
        vec3(0.0, 1.0, 0.0),
        vec3(1e-6, 1e-6, 1e-13),
    ];
    assert_every_order_accepted(points);
}

#[test]
fn needle_tetrahedron_does_not_depend_on_the_point_order() {
    assert_every_order_accepted([
        vec3(0.0, 0.0, 0.0),
        vec3(0.0, 1.0, 0.0),
        vec3(1.0, 0.0, 0.0),
        vec3(1e8, 3e8, 1e8),
    ]);
}
