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
