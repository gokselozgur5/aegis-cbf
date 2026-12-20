use aegis_envelopes::box_map::{active_bounds, map_reduced_row, map_row, ActiveBound, BoundSide};
use aegis_envelopes::boxbounds::{BoxBounds, BoxBoundsError};

#[test]
fn asymmetric_limits_identify_each_active_side() {
    let lower = [-3.0, 2.0, -0.5];
    let upper = [-1.0, 7.0, 4.0];

    assert_eq!(
        active_bounds([-3.0, 4.0, 4.0], lower, upper).unwrap(),
        [
            ActiveBound::Lower,
            ActiveBound::Interior,
            ActiveBound::Upper
        ]
    );
    assert_eq!(
        active_bounds([-1.0, 2.0, -0.5], lower, upper).unwrap(),
        [ActiveBound::Upper, ActiveBound::Lower, ActiveBound::Lower]
    );
    assert_eq!(
        active_bounds([-2.0, 7.0, 1.0], lower, upper).unwrap(),
        [
            ActiveBound::Interior,
            ActiveBound::Upper,
            ActiveBound::Interior
        ]
    );
}

#[test]
fn rejects_invalid_limits_and_nonfinite_commands() {
    assert_eq!(
        active_bounds([0.0], [1.0], [0.0]),
        Err(aegis_envelopes::box_map::BoxMapError::ActuatorBounds(
            BoxBoundsError::InvertedLimits { axis: 0 }
        ))
    );
    assert_eq!(
        active_bounds([f64::NAN], [-1.0], [1.0]),
        Err(aegis_envelopes::box_map::BoxMapError::NonFiniteCommand { axis: 0 })
    );
}

#[test]
fn mapping_survives_disabled_axes_removed_from_the_input() {
    let bounds = BoxBounds::<3, 2>::new([2.0, -4.0, -0.0], [2.0, 5.0, 0.0]).unwrap();
    assert_eq!(map_row(&bounds, 0).unwrap().axis, 1);
    assert_eq!(map_row(&bounds, 0).unwrap().side, BoundSide::Lower);
    assert_eq!(map_row(&bounds, 1).unwrap().axis, 1);
    assert_eq!(map_row(&bounds, 1).unwrap().side, BoundSide::Upper);

    let axes = [0, 2];
    assert_eq!(
        map_reduced_row::<3, 2>(&[-1.0, 0.0], &axes, 0)
            .unwrap()
            .axis,
        0
    );
    assert_eq!(
        map_reduced_row::<3, 2>(&[-1.0, 0.0], &axes, 0)
            .unwrap()
            .side,
        BoundSide::Lower
    );
    assert_eq!(
        map_reduced_row::<3, 2>(&[0.0, 1.0], &axes, 1).unwrap().axis,
        2
    );
    assert_eq!(
        map_reduced_row::<3, 2>(&[0.0, 1.0], &axes, 1).unwrap().side,
        BoundSide::Upper
    );
}

#[test]
fn asymmetric_box_rows_keep_independent_directions() {
    let bounds = BoxBounds::<2, 4>::new([-3.0, 2.0], [-1.0, 7.0]).unwrap();
    let expected = [
        (0, BoundSide::Lower),
        (0, BoundSide::Upper),
        (1, BoundSide::Lower),
        (1, BoundSide::Upper),
    ];
    for (row, (axis, side)) in expected.into_iter().enumerate() {
        let mapped = map_row(&bounds, row).unwrap();
        assert_eq!((mapped.axis, mapped.side), (axis, side));
    }
}
