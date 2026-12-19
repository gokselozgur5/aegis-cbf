use aegis_envelopes::boxbounds::BoxBounds;
use aegis_envelopes::slew::{intersect, SlewError};

#[test]
fn intersects_signed_rates_at_unequal_timesteps() {
    for (dt, expected_lower, expected_upper) in [
        (0.5, [-2.0, 2.0], [-1.5, 3.0]),
        (2.0, [-3.0, 5.0], [-3.0, 6.0]),
    ] {
        let bounds = intersect::<2, 4>(
            [-3.0, 0.0],
            [0.0, 6.0],
            [-1.0, 1.0],
            [-2.0, 2.0],
            [-1.0, 4.0],
            dt,
        );
        assert_eq!(
            bounds,
            BoxBounds::new(expected_lower, expected_upper).map_err(SlewError::ActuatorBounds)
        );
    }
}

#[test]
fn rejects_empty_intersections_and_invalid_timesteps() {
    assert_eq!(
        intersect::<1, 2>([-1.0], [1.0], [4.0], [-1.0], [1.0], 1.0),
        Err(SlewError::EmptyIntersection { axis: 0 })
    );
    for dt in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            intersect::<1, 2>([-1.0], [1.0], [0.0], [-1.0], [1.0], dt),
            Err(SlewError::InvalidTimestep)
        );
    }
}

#[test]
fn identifies_invalid_actuator_and_rate_pairs() {
    use aegis_envelopes::boxbounds::BoxBoundsError::{InvertedLimits, NonFiniteLimit};

    for (lower, upper, error) in [
        ([f64::NAN], [1.0], NonFiniteLimit { axis: 0 }),
        ([-1.0], [f64::INFINITY], NonFiniteLimit { axis: 0 }),
        ([2.0], [1.0], InvertedLimits { axis: 0 }),
    ] {
        assert_eq!(
            intersect::<1, 2>(lower, upper, [0.0], [-1.0], [1.0], 1.0),
            Err(SlewError::ActuatorBounds(error))
        );
        assert_eq!(
            intersect::<1, 2>([-1.0], [1.0], [0.0], lower, upper, 1.0),
            Err(SlewError::RateBounds(error))
        );
    }
}
