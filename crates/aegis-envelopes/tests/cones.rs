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
