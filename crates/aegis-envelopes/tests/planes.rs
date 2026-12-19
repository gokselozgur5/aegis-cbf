use aegis_envelopes::planes::{KeepInPlane, PlaneError};

#[test]
fn signed_margins_on_every_unit_box_face() {
    for axis in 0..3 {
        for direction in [-1.0, 1.0] {
            let mut normal = [0.0; 3];
            normal[axis] = direction;
            let plane = KeepInPlane::new(normal, (1.0 + direction) / 2.0).unwrap();

            let mut position = [0.5; 3];
            assert_eq!(plane.signed_margin(position), Ok(0.5));
            let (row, bound) = plane.velocity_row(position, 2.0).unwrap();
            assert_eq!(row.data, [normal]);
            assert_eq!(bound.data, [[1.0]]);
            assert!(row.data[0][axis] * direction <= bound.data[0][0]);
            position[axis] += direction * 0.5;
            assert_eq!(plane.signed_margin(position), Ok(0.0));
            let (row, bound) = plane.velocity_row(position, 2.0).unwrap();
            assert_eq!(row.data, [normal]);
            assert_eq!(bound.data, [[0.0]]);
            assert!(row.data[0][axis] * direction > bound.data[0][0]);
            assert!(row.data[0][axis] * -direction <= bound.data[0][0]);
            position[axis] += direction * 0.25;
            assert_eq!(plane.signed_margin(position), Ok(-0.25));
            let (row, bound) = plane.velocity_row(position, 2.0).unwrap();
            assert_eq!(row.data, [normal]);
            assert_eq!(bound.data, [[-0.5]]);
            assert!(0.0 > bound.data[0][0]);
            assert!(row.data[0][axis] * -direction <= bound.data[0][0]);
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

        let mut unit_normal = [0.0; 3];
        unit_normal[axis] = 1.0;
        let unit_plane = KeepInPlane::new(unit_normal, 1.0).unwrap();
        for coordinate in [0.75, 1.0, 1.25] {
            let position = [coordinate; 3];
            assert_eq!(
                plane.velocity_row(position, 2.0),
                unit_plane.velocity_row(position, 2.0)
            );
        }
    }
}

#[test]
fn rejects_invalid_and_unrepresentable_planes() {
    let tiny = f64::from_bits(1);
    assert_eq!(KeepInPlane::new([0.0; 3], 1.0), Err(PlaneError::ZeroNormal));
    assert_eq!(
        KeepInPlane::new([f64::NAN, 0.0, 0.0], 1.0),
        Err(PlaneError::NonFiniteCoefficient)
    );
    assert_eq!(
        KeepInPlane::new([1.0, 0.0, 0.0], f64::INFINITY),
        Err(PlaneError::NonFiniteCoefficient)
    );
    assert_eq!(
        KeepInPlane::new([tiny, 0.0, 0.0], 1.0),
        Err(PlaneError::UnrepresentablePlane)
    );
    assert_eq!(
        KeepInPlane::new([f64::MAX, tiny, 0.0], 0.0),
        Err(PlaneError::UnrepresentablePlane)
    );
}

#[test]
fn normalizes_extreme_scales_and_reports_margin_overflow() {
    for scale in [f64::from_bits(1), f64::MAX] {
        let plane = KeepInPlane::new([scale, scale, 0.0], scale).unwrap();
        assert_eq!(plane.signed_margin([0.5, 0.5, 0.0]), Ok(0.0));
        assert_eq!(
            plane.signed_margin([f64::MAX, f64::MAX, 0.0]),
            Err(PlaneError::NonFiniteMargin)
        );
        assert_eq!(
            plane.signed_margin([0.0, 0.0, f64::INFINITY]),
            Err(PlaneError::NonFinitePosition)
        );
    }
}

#[test]
fn rejects_a_projection_term_that_underflows_to_zero() {
    let plane = KeepInPlane::new([1.0, 0.25, 0.0], 0.0).unwrap();
    assert!(plane.signed_margin([0.0, f64::from_bits(1), 0.0]).is_err());
}

#[test]
fn validates_velocity_gain_and_bound() {
    let plane = KeepInPlane::new([1.0, 0.0, 0.0], 1.0).unwrap();
    for gain in [-1.0, -0.0, 0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            plane.velocity_row([0.0; 3], gain),
            Err(PlaneError::InvalidGain)
        );
    }

    let tiny = f64::from_bits(1);
    let (_, bound) = plane.velocity_row([0.0; 3], tiny).unwrap();
    assert_eq!(bound.data, [[tiny]]);
    for (position, gain) in [(-1.0, f64::MAX), (0.75, tiny), (1.25, tiny)] {
        assert_eq!(
            plane.velocity_row([position, 0.0, 0.0], gain),
            Err(PlaneError::UnrepresentableBound)
        );
    }
    assert_eq!(
        plane.velocity_row([f64::NAN, 0.0, 0.0], 1.0),
        Err(PlaneError::NonFinitePosition)
    );
    let oblique = KeepInPlane::new([1.0, 0.25, 0.0], 0.0).unwrap();
    assert_eq!(
        oblique.velocity_row([0.0, tiny, 0.0], 1.0),
        Err(PlaneError::UnrepresentableMargin)
    );
}
