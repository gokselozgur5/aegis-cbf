use aegis_envelopes::{
    planes::{KeepInPlane, PlaneError},
    poly_margin::limiting_face,
};

fn plane(outward: [f64; 3], offset: f64) -> KeepInPlane {
    KeepInPlane::new(outward, offset).unwrap()
}

#[test]
fn unequal_normal_scales_compare_euclidean_distances() {
    let faces = [plane([1.0, 1.0, 0.0], 1.0), plane([0.0, 0.0, 1.0], 1.0)];
    let limit = limiting_face(&faces, [0.5, 0.0, 0.6]).unwrap();
    assert_eq!(limit.face, 0);
    assert!((limit.distance - 0.5 / 2.0_f64.sqrt()).abs() <= 1e-12);
    assert_eq!(limit.active, [true, false]);
}

#[test]
fn ties_keep_every_flag_and_name_the_lowest_face() {
    let faces = [plane([2.0, 0.0, 0.0], 2.0), plane([0.0, 1.0, 0.0], 1.0)];
    let limit = limiting_face(&faces, [0.5, 0.5, 0.0]).unwrap();
    assert_eq!((limit.face, limit.distance), (0, 0.5));
    assert_eq!(limit.active, [true, true]);
}

#[test]
fn outside_position_names_the_most_violated_face() {
    let faces = [plane([1.0, 0.0, 0.0], 1.0), plane([0.0, 1.0, 0.0], 1.0)];
    let limit = limiting_face(&faces, [1.5, 3.0, 0.0]).unwrap();
    assert_eq!((limit.face, limit.distance), (1, -2.0));
    assert_eq!(limit.active, [false, true]);
}

#[test]
fn nonfinite_positions_are_rejected() {
    let faces = [plane([1.0, 0.0, 0.0], 1.0)];
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            limiting_face(&faces, [0.0, value, 0.0]),
            Err(PlaneError::NonFinitePosition)
        );
    }
}
