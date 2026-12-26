use aegis_geom::{Face, PolytopeError};
use aegis_linalg::{ColVec, Mat};

fn vec3(x: f64, y: f64, z: f64) -> ColVec<3> {
    Mat {
        data: [[x], [y], [z]],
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
