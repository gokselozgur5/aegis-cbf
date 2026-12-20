use aegis_envelopes::box_map::{active_bounds, ActiveBound};
use aegis_envelopes::boxbounds::BoxBoundsError;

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
