use aegis_envelopes::cones::{evaluate, ConeError, ConeStatus};

#[test]
fn rejects_squared_radius_rounded_to_zero() {
    assert_eq!(
        evaluate([0.0; 3], [0.0; 3], f64::MIN_POSITIVE),
        Err(ConeError::Unrepresentable)
    );
}

#[test]
fn rejects_squared_separation_rounded_to_zero() {
    assert_eq!(
        evaluate([f64::MIN_POSITIVE, 0.0, 0.0], [0.0; 3], 0.0),
        Err(ConeError::Unrepresentable)
    );
}

#[test]
fn compares_future_trajectories_with_analytic_closest_approach() {
    // Only the first coordinate changes, reaching zero at t = 2
    // for approaching paths. Receding paths are closest at t = 0.
    let cases = [
        ([4.0, 1.0, 2.0], [-2.0, 0.0, 0.0], 2.0, 5.0, 1.0),
        ([4.0, 1.0, 2.0], [2.0, 0.0, 0.0], 0.0, 21.0, 17.0),
        ([4.0, 0.0, 2.0], [-2.0, 0.0, 0.0], 2.0, 4.0, 0.0),
        ([4.0, 0.0, 1.0], [-2.0, 0.0, 0.0], 2.0, 1.0, -3.0),
        ([0.0, 0.0, 2.0], [2.0, 0.0, 0.0], 0.0, 4.0, 0.0),
    ];
    for (position, velocity, time, distance_squared, margin) in cases {
        let actual = evaluate(position, velocity, 2.0).unwrap();
        assert_eq!(actual.status, ConeStatus::Moving);
        assert_eq!(actual.time, time);
        assert_eq!(actual.distance_squared, distance_squared);
        assert_eq!(actual.margin, margin);
    }
}

#[test]
fn evaluates_an_oblique_three_dimensional_trajectory() {
    // At t = 1.5 the separation is [1, -1, 0], orthogonal to velocity.
    let actual = evaluate([-2.0, -4.0, -3.0], [2.0; 3], 1.0).unwrap();
    assert!((actual.time - 1.5).abs() < 1e-14);
    assert!((actual.distance_squared - 2.0).abs() < 1e-14);
    assert!((actual.margin - 1.0).abs() < 1e-14);
}

#[test]
fn reports_coincidence_and_stationary_clearance() {
    for velocity in [[0.0; 3], [1.0, 0.0, 0.0]] {
        let actual = evaluate([0.0; 3], velocity, 1.0).unwrap();
        assert_eq!(actual.status, ConeStatus::Coincident);
        assert_eq!(actual.time, 0.0);
        assert_eq!(actual.distance_squared, 0.0);
        assert_eq!(actual.margin, -1.0);
    }

    for (radius, margin) in [(1.0, 3.0), (2.0, 0.0), (3.0, -5.0)] {
        let actual = evaluate([2.0, 0.0, 0.0], [0.0; 3], radius).unwrap();
        assert_eq!(actual.status, ConeStatus::Stationary);
        assert_eq!(actual.time, 0.0);
        assert_eq!(actual.distance_squared, 4.0);
        assert_eq!(actual.margin, margin);
    }
}

#[test]
fn rejects_invalid_inputs_and_overflow() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for result in [
            evaluate([value, 0.0, 0.0], [0.0; 3], 1.0),
            evaluate([0.0; 3], [0.0, value, 0.0], 1.0),
            evaluate([0.0; 3], [0.0; 3], value),
        ] {
            assert_eq!(result, Err(ConeError::NonFiniteInput));
        }
    }
    assert_eq!(
        evaluate([0.0; 3], [0.0; 3], -1.0),
        Err(ConeError::NegativeRadius)
    );
    assert_eq!(
        evaluate([f64::MAX, 0.0, 0.0], [0.0; 3], 1.0),
        Err(ConeError::Unrepresentable)
    );
    assert_eq!(
        evaluate([1.0, 0.0, 0.0], [-f64::from_bits(1), 0.0, 0.0], 1.0),
        Err(ConeError::Unrepresentable)
    );
}
