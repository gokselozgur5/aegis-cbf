use aegis_envelopes::planes::KeepInPlane;

#[test]
fn signed_margins_on_every_unit_box_face() {
    for axis in 0..3 {
        for direction in [-1.0, 1.0] {
            let mut normal = [0.0; 3];
            normal[axis] = direction;
            let plane = KeepInPlane::new(normal, (1.0 + direction) / 2.0).unwrap();

            let mut position = [0.5; 3];
            assert_eq!(plane.signed_margin(position), Ok(0.5));
            position[axis] += direction * 0.5;
            assert_eq!(plane.signed_margin(position), Ok(0.0));
            position[axis] += direction * 0.25;
            assert_eq!(plane.signed_margin(position), Ok(-0.25));
        }
    }
}

#[test]
fn scaled_faces_intersect_at_the_unit_box_corner() {
    for (axis, scale) in [0.25, 3.0, 1024.0].into_iter().enumerate() {
        let mut normal = [0.0; 3];
        normal[axis] = scale;
        let plane = KeepInPlane::new(normal, scale).unwrap();
        assert_eq!(plane.signed_margin([1.0; 3]), Ok(0.0));
        assert_eq!(plane.signed_margin([0.75; 3]), Ok(0.25));
        assert_eq!(plane.signed_margin([1.25; 3]), Ok(-0.25));
    }
}
